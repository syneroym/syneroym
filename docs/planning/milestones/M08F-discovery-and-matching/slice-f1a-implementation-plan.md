# M08F slice F1a — Split directory into membership, exchange and inbox: implementation plan

*Reader: the developer (or AI) who carries out slice F1a, the tool that reviews
this plan, and the project owner, who answers the questions in section 2.1. You
do not have the planning conversation. This plan is meant to stand alone.*

**Status: plan written 2026-12-16 by Claude Opus 5.5 (Claude Code). Plan review rounds 1 and 2 by Claude Sonnet 5.5: 16 findings, all handled ([slice-f1a-review.md](slice-f1a-review.md)). On 2026-12-16 the owner answered Q1 to Q5 (section 2.1): Q2 to Q5 as recommended, and Q1 two PRs: parts 1 and 2 in the first, part 3 in the second.**

**Base.** Every link was checked on `feat/m08f-f1a-split-directory` at
`263142aa`, which is `main` after the merge of the exchange and membership
change doc ([PR #437](https://github.com/syneroym/syneroym/pull/437)). Code
links are relative to this folder. "EM doc:N" means line N of
[the exchange and membership change doc](../../changes/roym-exchange-membership/change.md),
and "VX doc:N" line N of [the value exchange change doc](../../changes/roym-value-exchange/change.md),
both on this base.

**Dependencies.** [task.md](task.md), "Slices": F1a needs F0. F0 is the change
doc. Its PR #437 is merged. All of the F0 branch, with the review fixes
`f8b965ac` and `e5b7cb1c`, is in `main`. The F0 row of [status.md](status.md)
still said "Plan reviewed". The owner said on 2026-12-16 to treat F0 as merged.
This commit sets that row to "Merged".

**Change docs.** The prompt names two: roym-exchange-membership and
roym-value-exchange. task.md names three more for M08F: roym-intent-matching,
roym-intents and roym-agreements. F1a meets no criterion of those three. The
EM doc's Tasks list gives F1a no IM, IN or AG row (EM doc:843). F1a also
changes no intent record field, so no criterion or deviation of theirs is
written by F1a. The shop and open foundation docs are done. F1a changes their
query and library (EM doc:33-34). The EM doc records those differences
(EM doc:659-663), so F1a writes nothing into them.

**Size and PR.** The EM doc's Tasks list sizes F1a as one slice (EM doc:843).
Section 7.4 shows that it is too large for one PR. The owner chose two PRs
(Q1). PR 439 holds parts 1 and 2. A second PR holds part 3. Both PRs follow
this one plan. The PRs are not open yet.

**Extra points.** The prompt's field for extra points of this slice was
"none".

## 0. Read first, and the rules

- `AGENTS.md`, all of it. The rules this slice touches most:
  - Function length (100 lines) and match arms (about 10 lines).
  - File size (800 lines). Section 7.4 lists the files near the limit. Two
    of them grow past the limit with this slice unless the plan's
    refactors land first: `crates/substrate/src/runtime/roym.rs` (715) and
    `crates/roym_web/tests/dual_build_parity/helpers.rs` (1 145, capped).
  - Module layout: `<name>.rs` beside `<name>/`, never `mod.rs`.
  - New crate naming: `crates/roym_membership` (`syneroym-roym-membership`),
    `crates/roym_exchange` (`syneroym-roym-exchange`), `crates/roym_inbox`
    (`syneroym-roym-inbox`).
  - Imports: types by `use`, functions through their parent module. This
    was the most common code-review finding in M08E. Grep your added lines
    for `::` chains before each commit.
  - Comments explain why, never which plan, slice or review finding. Run
    `python3 .github/scripts/check-planning-refs.py` before each push.
  - Reuse the test harness: the shared `TestHost`
    ([testing.rs](../../../../crates/roym_core/src/testing.rs)) for service
    tests; `SubstrateTestContext` and `common/roym.rs` for substrate tests;
    the parity harness for both builds.
  - Mandatory ratchet update: `xtask/oversized-test-files.txt` and the
    duplication percent move with this slice (section 7.4).
  - "Writing for readers" and the section "How this is shown to an end user".
- [session-strategy.md](../../session-strategy.md).
- [task.md](task.md): the F1a row and the "Open before planning" list.
- The EM doc. The parts F1a builds:
  - Terms (EM doc:39-55), Problem (:57-73), Scope (:85-108).
  - Acceptance criteria EM-1 to EM-8, EM-10, EM-12, EM-15, EM-16, EM-18,
    EM-19, EM-39, EM-40, EM-41 (EM doc:114-167).
  - Facts checked in the code (:171-199). Each is still true on this base.
  - Services after the split (:201-228), The membership authority
    (:230-275), Exchange settings and the publishing policy (:277-306),
    The status cache (:308-330), Publishing (:332-343), One query
    (:345-357), One search path (:359-392), The search client (:394-421),
    Wire-reachable methods (:534-550), First values (:552-589), Storage
    (:591-602), Security notes (:604-614), The Hub and `roymctl`
    (:616-639), Differences (:641-664).
  - Questions 1, 2, 3, 4, 16, 17, 18 and 19 and their decisions
    (:685-836).
  - The Tasks list for F1a and F1b (:843-844).
- The value exchange doc: VX-30 to VX-32 (VX doc:189-191), the Search client
  row (VX doc:229), and "Standing" (VX doc:514).
- [slice-f0-review.md](slice-f0-review.md): the findings on the change doc.
  P1, P11, P16, P17, P18 and P21 are about F1a. Section 7.3 lists what this
  plan takes from them and from the M08E reviews.
- [M08E slice-e4c-implementation-plan.md](../M08E-eeps/slice-e4c-implementation-plan.md):
  this plan copies its layout.

### Terms used in this plan

- **SynOrg:** an organisation that runs on a Roym node. Its owner runs it
  ([TERMINOLOGY.md](../../../TERMINOLOGY.md)).
- **Membership authority** (short: **authority**): the SynOrg role that
  vouches for members. It signs membership credentials, revocations and
  suspensions. Built as the `membership` service.
- **Exchange:** the SynOrg role that holds published offerings and answers
  searches. Built as the `exchange` service. Its **server half** is the
  index. Its **client half** is the person's own list of exchanges, their
  trusted authorities and their searches.
- **Membership status:** an authority's signed records about one member
  (`MembershipEvidence`,
  [membership.rs:93](../../../../crates/roym_core/src/membership.rs#L93)).
  Today's code calls it "standing".
- **Status cache:** the exchange's copy of each member's membership status
  from each authority in its policy.
- **Changes feed:** `membership.changes`, which lists the members whose
  status changed after a given time.
- **Publishing policy:** the exchange's rule for who may publish. Mode
  `open`, or mode `members` with a list of authorities.
- **Trusted authorities:** a person's own list of authorities whose
  credentials count as positive for them. It replaces today's issuer that is
  pinned to each directory.
- **Routing id:** the address that another node uses to call one service
  of a person's Roym app. It is the service's member master DID
  ([admit.rs:83](../../../../crates/roym_core/src/admit.rs#L83)).
- **Drive:** a local call that the node's wake worker makes on a timer or on
  an event ([ADR-0031](../../../decisions/0031-node-local-wake.md)).
- **Sibling call:** a call from one Roym service to another on the same
  node, through `depends_on` and `CallTarget::Dependency`. It arrives as
  `Caller::Internal`.
- **Part:** one build stage of this slice (section 6). Part 1, part 2 and
  part 3 each end with `mise run verify` passing and a commit, so each part
  can be built in its own session. PR 439 holds parts 1 and 2; the second
  PR holds part 3 (Q1).

## 1. What F1a does, in one paragraph

Today one Roym service, `directory`, is a SynOrg's member list, its search
index and each person's list of directories, all in one. F1a splits it into
three services with the same behaviour for one SynOrg on one node:
`membership` (the authority), `exchange` (the index and the person's search
client) and `inbox` (an empty shell that F4 fills). The exchange no longer
reads the member list. It reads membership status through a changes feed,
keeps it in a status cache, and is woken by a `membership.status` event, so a
revocation still removes a member's offerings within seconds. Search uses one
query format: `exchange.search` takes the browse query, and the person's
search across exchanges (`exchange.find`) uses it too. The federated query
library merges first and verifies only what enters the page. Each person
keeps a list of trusted authorities in place of an issuer pinned to each
directory. A result's membership status shows "unknown authority" or "no
credential" when no trusted authority vouches for it. Only the exchange hides
one offering; an authority suspends a whole membership only. Every method,
Hub screen, `roymctl` command, backup bundle and test moves to the new names.

## How this is shown to an end user

- Bob runs a guild on his node. On the SynOrg screen he now sees two parts,
  **Membership** and **Exchange**. One button sets up both, and the exchange
  then accepts the guild's own members, as today.
- Asha is a guild member. She publishes her offering to Bob's exchange, as
  she published to Bob's directory before.
- Carol opens the **Exchanges** tab (it was called Directory) and adds Bob's
  exchange. The Hub shows the guild that vouches for its members and offers
  it for her **Trusted authorities** list, not ticked. Carol ticks it.
- Carol types a few words and picks a category, as on the Directory tab
  today. She finds Asha's offering, marked as a valid member of Bob's guild.
  When she opens one exchange on its own, she gets the same filter panel she
  uses at a shop. If Carol had not
  ticked the guild, the same result would say "unknown authority".
- Bob revokes Asha's credential. A few seconds later Asha's offering no
  longer shows in a search of Bob's exchange.
- Bob hides one offering that breaks his exchange's rules, on the Exchange
  part of the SynOrg screen. The member panel no longer has a field for one
  offering.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-exchange status_cache` and
  `-p syneroym-roym-membership changes`: the feed pages members in order, and
  the exchange rewrites a member's listed windows after one feed read.
- `cargo nextest run -p syneroym-substrate --test roym_exchange_e2e`: on one
  node, a credential lists an offering, a revocation removes it within 5 s,
  and a second node finds it with a trusted authority.
- `mise run demo` runs the new story 90 (`90-roym-exchange.spec.ts`).

## 2. Points for the owner

### 2.1 Questions

**Q1. One PR or several?**

F1a touches about 120 files outside the crate it removes (section 7.4). It
also changes behaviour in three ways that each need their own review: the
query format and the library (EM-18, EM-19), trust (EM-16), and the split with
the status cache (EM-1 to EM-8, EM-12).

- (a) One PR, as the EM doc's Tasks list implies.
- (b) Two parts. Part 1: one query and trusted authorities, still inside
  `directory`. Part 2: the split and every rename.
- (c) Three parts. Part 1: one query and trusted authorities, inside
  `directory`. Part 2: `membership` splits out of `directory`; `directory`
  reads the status cache through the feed. Part 3: `directory` becomes
  `exchange`, the `inbox` shell, every rename, the name guard and story 90.

Recommendation: (c). Each part has one kind of change. Part 1 is behaviour
in one service. Part 2 is architecture (a new service, the feed, the cache, the
event and the wake). Part 3 is mostly mechanical renames, which a reviewer can
read quickly when nothing else is in it. Each part passes `mise run verify` on
its own, because the Hub, `roymctl` and the tests move with the code in each
part. The cost: the Hub search screen and the SynOrg screen change in two
parts each. Section 6 is written for (c). Under (a) or (b), the steps stay in
the same order in fewer PRs.

**Decided 2026-12-16, owner:** two PRs, one plan. The owner wants as few PRs as possible, but accepts more where they are needed against drift or context size. PR 439 holds parts 1 and 2. The second PR holds part 3. Reason for this cut: parts 1 and 2 are the behaviour changes, and part 3 is the mass rename (about 120 files). Kept apart, a reviewer reads the behaviour changes without renames around them, and reads the rename quickly because nothing else is in it. Against context size, the three parts stay as build stages: each ends with `mise run verify` passing and its own commit, so part 1 and part 2 can be built in two sessions on the same branch. Section 6 keeps its three parts.

**Q2. How does the exchange call the authority on its own node?**

The EM doc says the same-node feed read is "the same feed call" as for a
remote authority, and arrives as `Caller::Internal` (EM doc:322, fact 12 at
EM doc:186). Fact 12 rests on a same-node `directory.publish-to-source`
loopback through `CallTarget::Service`
([publication_ops.rs:316-327](../../../../crates/roym_directory/src/app/publication_ops.rs#L316)).
I did not find a test that proves such a loopback arrives as `Internal` in
both builds. The host marks only a local dispatch as `Local`
([host_capabilities.rs:373](../../../../crates/sandbox_wasm/src/host_capabilities.rs#L373),
[host.rs:728](../../../../crates/app_host_native/src/host.rs#L728)).

- (a) A sibling call. `exchange` declares `depends_on = ["catalog",
  "membership"]` and calls `membership.changes` and `membership.status` with
  `CallTarget::Dependency("membership")`. One feed-read function takes the
  call target, so F1b passes `CallTarget::Service(address)` for an authority
  on another node. `membership` still depends on nothing.
- (b) `CallTarget::Service(<own membership routing id>)`, as the EM doc says.
  Part 2 first adds a test that proves the loopback arrives as `Internal` in
  both builds.

Recommendation: (a). It needs no proof about the loopback path, and a sibling
call is how every other same-node call in Roym works (`transaction` →
`obligation`). The feed code stays one function. It is a Deviation from the
EM doc's services table (EM doc:208) and must be written there (section 2.3).

**Decided 2026-12-16, owner:** as recommended: (a). Recorded as D-EM-1 in the EM doc.

**Q3. Does F1a read a missing status row at publish time, for the own
authority?**

The EM doc puts the publish-time read (EM-13) in F1b (EM doc:844). Without it,
a member who gets a credential and publishes at once is refused until the
drive has read the feed. The event wakes the drive within seconds, but a
person who publishes in that time sees `not-admitted`. Today the publish is
admitted at once, because the directory reads its own member list.

- (a) Yes. On `exchange.publish` in mode `members`, when the own authority's
  row for the publisher is missing or older than `status_cache_secs`, read
  it first with one sibling call to `membership.status`. F1b extends the same
  code to remote authorities with `call-all`.
- (b) No. Keep the EM doc's split. Tests and demos wait for the drive.

Recommendation: (a). It keeps the slice's promise "same behaviour as today",
and it is the code F1b needs anyway. EM-13's rule that `exchange.search`
never calls an authority holds in F1a.

**Decided 2026-12-16, owner:** as recommended: (a). Recorded as D-EM-2 in the EM doc.

**Q4. Does F1a build `exchange.check-status` against the trusted authority
(EM-17)?**

Today `directory.check-standing { source, member_did }` asks a source
directory for `directory.standing` and judges the answer with that
directory's pinned issuer
([held.rs:102-150](../../../../crates/roym_directory/src/app/held.rs#L102)).
EM-16 (in F1a) removes the pinned issuer. After that, the old method has no
issuer to judge with, and after the split the exchange no longer serves
membership status.

- (a) Yes. `exchange.check-status { issuer_did, member_did }` finds the
  trusted authority with that `issuer_did` and calls its `membership.status`
  directly. That is EM-17. F1b then has nothing left of EM-17.
- (b) No. Keep a temporary `check-standing` that asks the exchange, which
  forwards to its authority. Remove it in F1b.

Recommendation: (a). (b) builds a method only to delete it one slice later,
and it needs an exchange to make outbound calls for a stranger's member. (a) is
one remote call with today's helper (`call_remote`,
[remote_call.rs:17](../../../../crates/roym_directory/src/app/remote_call.rs#L17)).
It moves EM-17 from F1b to F1a. task.md and the EM doc's Tasks list must say
so at close-out (section 9).

**Decided 2026-12-16, owner:** as recommended: (a). Recorded as D-EM-3 in the EM doc.

**Q5. What happens to the two `SearchQuery` filters that the browse query
does not have?**

`SearchQuery` has `open_to` and `extension`
([directory.rs:165-184](../../../../crates/roym_core/src/directory.rs#L165)).
The browse query has neither
([browse.rs:75-109](../../../../crates/roym_core/src/browse.rs#L75)). No
caller sends them today: the Hub sends `text` and `categories`, and
`roymctl` sends `categories`, `limit`, `text` and `area` (point 2.2-3). Only
the parity scenario 245 tests `extension`
([directory_extension.rs](../../../../crates/roym_web/tests/dual_build_parity/directory_extension.rs)).
Removing `directory.search` (EM doc question 2) removes both filters.

- (a) Drop both. Scenario 245 goes. A backlog row records the loss. F3 adds
  hard filters to the browse query and can add `open_to` there (EM doc
  question 12 is about it).
- (b) Add `open_to` and `extension` to the browse query now, as optional
  fields. The shop evaluator (`roym_core::browse::eval`) applies them too,
  because the query is shared. Each needs a column in the exchange's index
  and in `catalog`'s `intent_browse` projection.

Recommendation: (a). Nobody can use the filters today, so nothing a person
sees changes. (b) adds two index columns in two services for no caller, and
F3 is where the hard filters are designed. It is a Deviation from the EM
doc, which does not mention the two fields.

**Decided 2026-12-16, owner:** as recommended: (a). Recorded as D-EM-4 in the EM doc.

### 2.2 Points found while reading

These need no owner answer. Each one changes what the implementer does.

1. **The data layer reads rows only in id order**
   ([data-layer.wit:144](../../../../crates/wit_interfaces/wit/data-layer/data-layer.wit#L144)).
   The feed (EM-6) needs `(updated_at_secs, member_did)` order. Decision
   D-F1a-4 reads the change pages with the `updated_at_secs` index and sorts
   in the guest, and reads the full pass (`since_secs = 0`) in id order.
2. **Story 30 runs the developer guide's own code blocks**
   ([30-roym-client.spec.ts:7-14](../../../../crates/substrate/tests/e2e/demo/30-roym-client.spec.ts#L7);
   `roym directory.find` at
   [30-roym-client.sh:153](../../../../crates/substrate/tests/e2e/demo/30-roym-client.sh#L153)).
   So the guide's "Build a Roym client" section must change in the same part
   as the method names (part 3). The query body `{"query":{"text":"plumber"}}`
   is valid browse query JSON, so part 1 does not break it.
3. **The Hub and `roymctl` send different find queries.** The Hub sends
   `{ text?, categories? }`
   ([directory.ts:352-355](../../../../crates/roym_web/ui/src/screens/directory.ts#L352)).
   `roymctl` sends `{ categories, limit, text?, area? }`
   ([find.rs:68-81](../../../../apps/roymctl/src/commands/roym/find.rs#L68)).
   The browse query has one `category` (a category and its subtree) and
   `page.size` ([browse.rs:79-108](../../../../crates/roym_core/src/browse.rs#L79)).
   So a find takes one category after part 1. The Hub's filter panel already
   picks one category at a shop (`shop/directory_browse.ts`). This is
   audit row B3.
4. **`roym.rs` and `helpers.rs` pass their size limits.** The native wiring
   `crates/substrate/src/runtime/roym.rs` is 715 lines. Each service has a
   45-line `init_roym_<service>` function
   ([roym.rs:449-490](../../../../crates/substrate/src/runtime/roym.rs#L449)),
   and three replace one. The parity `helpers.rs` is capped at 1 145 lines
   (`xtask/oversized-test-files.txt:20`) and names `directory` in 11 places
   ([helpers.rs:285-1122](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L285)).
   Decisions D-F1a-10 and D-F1a-11 make both table-driven before part 2 adds
   services.
5. **Removal is no longer in the same call.** Today a revocation rewrites the
   member's index rows in the same call
   ([standing.rs:211-212](../../../../crates/roym_directory/src/app/standing.rs#L211)).
   After part 2 it happens on the exchange's drive, woken by the event
   (EM-12, within 5 s). Every test that revokes or suspends and then searches
   at once must wait for it: `trust.rs` in the parity harness and
   `roym_trust_e2e.rs`. The parity harness has no wake worker, so its tests
   call `exchange.drive` by hand (D-F1a-7).
6. **`TestHost` records only the last call, and `call_all` panics**
   ([testing.rs:494-572](../../../../crates/roym_core/src/testing.rs#L494)).
   EM-3 check (3) asserts `last_call().is_none()` and
   `tracked_calls().is_empty()` after each `membership` and `inbox` unit
   test. A `call_all` would panic, so the test fails then too.
7. **The node key name comes from the service name.** `member-roym#directory-0`
   is read by `global-setup.ts:153`, `20-roym-setup.sh:36` and
   `30-roym-client.sh:83`. Part 3 changes them to `member-roym#exchange-0`,
   and part 2 adds `member-roym#membership-0` where a script needs the
   authority's address.
8. **Two signing services.** `membership` signs credentials, revocations and
   suspensions. `exchange` signs hide decisions (EM-15). Both need a
   record-signing certificate. The signing lists gain `membership` (part 2)
   and rename `directory` to `exchange` (part 3): the Hub's
   `SIGNING_SERVICES` ([enrolment.ts:7-15](../../../../crates/roym_web/ui/src/session/enrolment.ts#L7)),
   `roymctl`'s ([signing.rs:12-13](../../../../apps/roymctl/src/commands/roym/signing.rs#L12)),
   and the substrate test list ([common/roym.rs:39-40](../../../../crates/substrate/tests/common/roym.rs#L39)).
   So a fresh node enrols one more service.
9. **The Hub and `roymctl` send a suspension differently.** The Hub sends no
   `scope` when the listing field is empty, and `{ kind: "intent" }` when it
   is filled
   ([synorg_members.ts:174-227](../../../../crates/roym_web/ui/src/screens/synorg_members.ts#L174)).
   `roymctl` always sends a scope
   ([directory.rs:406-410](../../../../apps/roymctl/src/commands/roym/directory.rs#L406)).
   After part 2 both send no scope, and `member.suspend` refuses
   `{ kind: "intent" }` with `scope-not-supported` (EM-15).
10. **"directory" is still a wire value in three places.**
    `ThumbSource::Directory` (wire `"directory"`,
    [output.rs:55-60](../../../../crates/roym_core/src/browse/output.rs#L55)),
    `HitSource.directory` ([merge.rs:13-19](../../../../crates/roym_federated_query/src/merge.rs#L13))
    and `SearchOutput.directory`
    ([method/directory.rs:57-67](../../../../crates/roym_core/src/method/directory.rs#L57)).
    EM-39 says no wire field says "directory". Part 1 removes `SearchOutput`
    and renames the hit field to `source`. Part 3 renames the thumb value to
    `"exchange"`. The guard (T40) then has an empty allow-list.
11. **The Hub catalog has 75 message ids with "directory" in the id, and 9
    more with it only in the English text.** The catalog test fails on an
    unused id
    ([catalog.test.ts:164-176](../../../../crates/roym_web/ui/src/i18n/catalog.test.ts#L164))
    and on a Hindi file that does not have exactly the English ids (:73-76).
    So each part renames or removes the ids it stops using, in both files.
12. **AGENTS.md says two different things about `CallTarget::Service`** (EM
    doc fact 11). Part 2 rewrites the services paragraph, so it fixes both
    sentences.
13. **Backlog rows link into `crates/roym_directory`.** About 20 rows of
    section 11 of [deferred-backlog.md](../../deferred-backlog.md) name files
    under that crate. Part 3 updates each link to the new file, so no row
    points at a deleted file.
14. **`ROYM_BINDINGS` is checked against the manifest**
    ([roym.rs:559-568](../../../../crates/substrate/src/runtime/roym.rs#L559),
    test in `runtime/roym/tests.rs`). Every new `depends_on` edge needs a row,
    or the build fails.
15. **`aggregate` exists but no Roym crate uses it**
    ([lib.rs:273](../../../../crates/app_host/src/lib.rs#L273)). D-F1a-4 does
    not use it either, so the feed adds no new data-layer path to the WASM
    build.

### 2.3 Deviations the implementer writes

Write each one under `## Deviations` of the EM doc, as it is built. Items
1, 4 and 8 are owner decisions (Q2 to Q5), recorded in the EM doc's
`## Decisions` as D-EM-1 to D-EM-4. Items 9 to 11 come from the plan review
(round 1, P1, P2 and P4) and are recorded there as D-EM-5 to D-EM-7. The
Deviation entry names the decision and the code. Number later build
decisions from D-EM-8. Item 5 is already in the EM doc's "Differences from
the overview and sibling changes" table; its Deviation entry names the
code.

1. Q2 (a): `exchange` depends on `membership`, and the same-node feed read is
   a sibling call (EM doc:208 and :322 say `CallTarget::Service`).
2. `membership.info` answers `address`, the service's own routing id
   (`admit::service_id`). The EM doc's output (EM doc:249) has no such field.
   The Hub's "set up both" action and the trust offer need the authority's
   address.
3. The feed has two read orders (D-F1a-4): `since_secs = 0` pages in
   `member_did` order; `since_secs > 0` pages in `(updated_at_secs,
   member_did)` order. EM-6 names only the second.
4. Q3 (a) and Q4 (a): F1a builds the publish-time read for the own authority
   (part of EM-13) and all of EM-17. The Tasks list (EM doc:843-844) moves
   them.
5. `ThumbSource` wire value `"directory"` becomes `"exchange"`; the merged
   hit's `sources[].directory` becomes `sources[].source`; `BrowseOutput`'s
   `issuers` map becomes the `memberships` list (point 2.2-10). The shop
   change doc set the first and the third.
6. A find takes one category, not a list (point 2.2-3).
7. The status cache's row has no `authority_address` field in F1a
   (D-F1a-6). F1b adds it with remote authorities.
8. Q5 (a): the `open_to` and `extension` filters of `SearchQuery` are gone,
   and the browse query does not have them.
9. D-EM-5: one drive starts no new work after 3 s (not 20 s), and the wake's
   `timeout_ms` is 5 000 (not 30 000), because a guest call stops after 5 s
   (EM doc fact 21). `exchange.import` runs one bounded drive, not a whole
   full read.
10. D-EM-6: the feed cursor's next pass starts at the first page's
    `answered_at_secs` minus 60 s, not at the last seen time minus 60 s.
11. D-EM-7: the client verifies at most 2 trusted pairs per member and 70
    pairs per find; past the cap a result is `Unknown { reason:
    "check-limit" }`.

## 3. What F1a meets

### 3.1 Criteria, per change doc

**Exchange and membership doc** (EM doc:843, with Q3 and Q4).

| Id | What F1a builds | Part | Tests (section 7.1) |
| --- | --- | --- | --- |
| EM-1 | `membership`, `exchange` and `inbox` replace `directory` in the manifest, `services::ALL`, the route table, the native bindings and the WASM build; `directory.*` answers `-32601` locally | 2 (`membership`), 3 (rest) | T30, T31, T41 |
| EM-2 | authority settings without exchange settings, and the reverse; codes `no-exchange` and `no-authority` | 2, 3 | T17, T32 |
| EM-3 | the three checks: source scan, `cargo metadata` check, `TestHost` saw no call | 3 | T42, T43, T18 |
| EM-4 | the wire tables of section 4 (B11); unknown input fields ignored on a wire method and refused on a local one | 2, 3 | T33, T34 |
| EM-5 | `membership.status` answers what `directory.standing` answers | 2 | T14 |
| EM-6 | `membership.changes`: pages of 100 members or 512 KiB, both read orders, `reload` after 30 days, empty rows kept 30 days | 2 | T10 to T13 |
| EM-7 | same-node caller only: `membership.changes` admits only `Caller::Internal`, `-32013` otherwise | 2 | T15 |
| EM-8 | one `membership.status` event after each status write commits; one event for a bulk pass | 2 | T16, T52 |
| EM-9 (part) | mode `members` with the own authority only; the verdict list in `data`; a policy change rewrites the windows | 2 | T20, T21, T51, T56 |
| EM-10 | `policy` has no default; mode `open` admits any verified caller; `roymctl roym exchange serve` fills the own authority or needs `--open` | 2, 3 | T22, T23, T47 |
| EM-12 | same-node removal within 5 s through the feed, woken by the event; the drive stays inside the guest's time limit | 2 | T24, T44, T53, T54 |
| EM-13 (part) | Q3 (a): the publish-time read for the own authority, after the rate limit and counted in it; search never calls an authority | 2 | T25, T26, T55 |
| EM-15 | `exchange.hide`, `.unhide`, `.decisions`; `member.suspend` refuses scope `intent`; the member panel and `--intent` go | 2 | T27, T28, T50 |
| EM-16 | trusted authorities, one row per issuer; labels `unknown-authority` and `no-credential`; no pinned issuer; at most 70 pair checks for one find | 1 | T5 to T7, T45, T57 |
| EM-17 | Q4 (a): `check-status { issuer_did, member_did }` against the trusted authority | 1 (as `directory.check-status`), 3 (rename) | T8, T45 |
| EM-18 | `exchange.search` takes `{ query }` with the browse query; `directory.search` and `SearchQuery` go | 1 (as `directory.browse`), 3 (rename and wrapper) | T1, T35 |
| EM-19 | `find` runs the browse query on up to 8 sources; merge first, verify at most 70; the worst case on the WASM build, also with hostile pairs | 1 | T2 to T4, T9, T58 |
| EM-39 | every rename; the guard on method names, wire values, Hub strings and `services::DIRECTORY` / `roym:directory` | 3 | T40 |
| EM-40 | `membership.export`/`.import` and `exchange.export`/`.import` carry only their own collections; a `directory` bundle, or the other new service's bundle, is refused by its section names before any write; `inbox` is not backed up | 2, 3 | T29, T36, T46 |
| EM-41 (story 90) | story 90: publish to an exchange, find it with a trusted authority | 3 | T48 |

EM-9 (the rest), EM-11, EM-13 (the rest) and EM-14 stay in F1b. EM-20 to
EM-38 and EM-42 are F2 to F5. EM-41's story 91 is F2.

**Value exchange doc:**

| Id | What F1a builds | Tests |
| --- | --- | --- |
| VX-30 | through EM-1 and EM-2, on one node: an authority without an exchange, and the reverse | T17, T32 |
| VX-32 | through EM-16 | T5, T45, T48 |

VX-31 needs authorities on other nodes (F1b). F1a meets its last sentence
("the client's own check shows the revocation at its next look") through
EM-17 (T8). The row stays open until F1b.

### 3.2 Schema versions

`DIRECTORY_SCHEMA_VERSION` (10,
[directory.rs:26](../../../../crates/roym_core/src/directory.rs#L26)) goes in
part 3. `membership` and `exchange` each get their own `SCHEMA_VERSION`,
starting at 1 (EM doc:600). `inbox` has none, because it has no backup. In
part 1, `directory`'s version goes from 10 to 11 (the `sources` row changes
shape and `trusted_authorities` is new). Pre-release rule: no compatibility
shim, no migration ladder. An old bundle with the wrong version or name is
refused.

## 4. Behaviour-change audit

Every wire or behaviour change. Everything not listed stays the same. The
"Part" column says when it lands.

| # | Part | Change | Who sees it |
| --- | --- | --- | --- |
| B1 | 1 | `directory.search` and `SearchQuery` are removed. The library calls `directory.browse` with the browse query | other nodes' clients; `roymctl`; tests |
| B2 | 1 | `directory.find` takes `{ query: BrowseQuery }`. Its answer is the library's `Page`, with `sources[].source` in place of `sources[].directory` | the Hub's search; `roymctl roym directory find`; story 30 |
| B3 | 1 | A find takes one `category` (and its subtree), `page.size` in place of `limit`, and the browse query's `area` | the Hub's search; `roymctl` (`--category` once) |
| B3b | 1 | Q5 (a): a find can no longer filter by `open_to` or `extension`. No Hub or `roymctl` caller sent them | other nodes' clients only; parity scenario 245 goes |
| B4 | 1 | `BrowseOutput.issuers` (a map) becomes `memberships: [{ member_did, issuer_did, evidence }]`. A shop still sends none | `directory.browse` readers; `browse-source`; shapes |
| B5 | 1 | The client parses and merges every source first, then verifies only what enters the page: at most 50 shown and 20 refused. It no longer cuts each source to 10 before checking | the Hub's search results; their order may change when a source has more than 10 |
| B5b | 1 | A find across sources refuses `page.cursor` (`cursor-not-supported`) and clamps `page.size` to 50. Its merged page has no facets, and the merge does not sort across sources. The Hub's find screen keeps today's text box and one category, with no sort control. Browsing one source keeps the full filter panel. A backlog row covers a sort and paging across sources | the Hub's search; `roymctl roym directory find` |
| B6 | 1 | A source row has no `issuer_did`. `directory.add-source` refuses `issuer_did` with `-32602` (a local method) | the Hub; `roymctl roym directory add --issuer` goes |
| B7 | 1 | New local methods `trust.list`, `trust.add { address }`, `trust.remove { issuer_did }`, routed `Owner` under `trust.`. One row per `issuer_did`; adding the same issuer again replaces its address. The input is the authority's address, and the row stores `{ issuer_did, address, name }` with the authority's own address (in part 1 that is the exchange's, since `directory` is the authority). Part 2: the Hub takes the address from the exchange's `info.policy`, and `trust.add` asks the authority's own `membership.info` | the Hub; `roymctl roym trust …` |
| B8 | 1 | A result's membership label: the trusted issuer's verdict; else `unknown-authority`; else `no-credential`. The words `issuer-not-pinned` and `issuer-changed` go | the Hub's search and Memberships tab |
| B9 | 1 | `directory.check-standing { source, member_did }` becomes `directory.check-status { issuer_did, member_did }`; `held_memberships` is keyed by issuer | the Hub's Memberships tab; `roymctl roym directory standing` |
| B10 | 2 | New service `membership`. `member.*`, `credential.*`, `revocation.*` route to it. New methods `membership.settings`, `.set-settings`, `.info` (wire `Open`), `.status` (wire `Open`, was `directory.standing`), `.changes` (wire `VerifiedOnly`, admits only `Caller::Internal` in F1a), `.export`, `.import`, `.signing-status`, `.install-signing-certificate`, `.ping` | the Hub's SynOrg screen; `roymctl`; other nodes |
| B11 | 2, 3 | Wire tables: `membership` = `membership.info` `Open`, `.status` `Open`, `.changes` `VerifiedOnly`. `exchange` (part 2 still `directory`) = `.info` `Open`, `.search` `Open`, `.publish` `VerifiedOnly`. `inbox` = none. `directory.standing` leaves the wire | other nodes |
| B12 | 2 | Settings split. `membership.set-settings` takes `{ name, rules, area, categories, support_contact, dispute_path }`. The exchange's `set-settings` takes those plus `retention_secs`, `publication_limits`, `policy`, `status_cache_secs`; `policy` is required (`-32602` without it) | the Hub's SynOrg screen; `roymctl … serve` |
| B13 | 2 | Admission runs after the rate limit, and a refused publish is counted in it. Mode `members` admits an intent only when the cached status from the own authority is valid for it. Refusal `{ admission: "not-admitted", verdicts: [{ authority, verdict }] }` in place of `{ admission, membership }` | publishers |
| B14 | 2 | Mode `open` admits any verified caller's verified intent within the publication limits | publishers |
| B15 | 2 | A revocation, suspension or credential change reaches the exchange's index on its next drive, woken by the event, not in the same call (within 5 s) | searchers; tests |
| B16 | 2 | `membership` records a `membership.status` event after each status write | the node's event bus; `exchange` wakes on it |
| B17 | 2 | `exchange` wakes every 60 s and on `membership.status` (timeout 5 s) and runs `.drive`. One drive starts no new work after 3 s and continues on the next drive. With no exchange settings it returns at once. In part 2 the prefix row `directory.` also lets the owner call `directory.drive` by hand; it is harmless, and part 3's exact rows leave it out | every node |
| B18 | 2 | A status row with empty evidence stays for 30 days (was deleted) | `membership.changes` readers |
| B19 | 2 | `member.suspend` refuses scope `intent` with `scope-not-supported`. New local `exchange.hide`, `.unhide`, `.decisions` (part 2 still `directory.`). A republish over an active hide answers `hidden-by-exchange` | operators; the Hub's member panel loses the listing field; `roymctl … member suspend --intent` goes |
| B20 | 2 | `credential.issue` and the other authority methods with no authority settings answer `-32602` with `data.code = "no-authority"`. `exchange.publish` with no exchange settings answers `data.code = "no-exchange"` | operators; publishers |
| B21 | 2 | `membership.info` answers `{ name, rules, area, categories, support_contact, dispute_path, member_count, issuer_did, signing_did, address }` or `null`. The exchange's `info` loses `member_count` and gains `policy` (each entry of `policy.authorities` is `{ issuer_did, address }`, the authority's own routing id) and `status_cache_secs` | the Hub's add-exchange probe; other nodes |
| B22 | 2 | Backup: `membership.export`/`.import` hold `authority_settings`, members, credentials, revocations, `authority_decisions`; the exchange's hold `exchange_settings`, publications, publication log, `hide_decisions`, sources, trusted authorities, held memberships. No section name is shared. `membership.import` records one event | backup and restore |
| B23 | 2 | A fresh node enrols `membership` for record signing | the Hub's first-run enrolment; `roym enrol-signing` |
| B24 | 3 | Every `directory.*` method becomes `exchange.*` (section 5, D-F1a-12). `directory.*` answers `-32601` | the Hub, `roymctl`, other nodes |
| B25 | 3 | `exchange.search` takes `{ query }` in place of a bare browse query. Unknown fields are ignored (OF-18), so F5's `hops`, `budget_ms` and `visited` pass an F1a exchange | other nodes |
| B26 | 3 | New service `inbox`: `public`, no wire method, local `inbox.ping` only; no mailbox yet | every node |
| B27 | 3 | `ThumbSource` value `"directory"` becomes `"exchange"` | the Hub's thumbnails; `roymctl roym browse` (`picture: exchange`) |
| B28 | 3 | Hub: the Directory tab becomes **Exchanges**, with a **Trusted authorities** list; the SynOrg screen has **Membership** and **Exchange** parts; adding an exchange offers its authorities, not ticked | end user |
| B29 | 3 | `roymctl`: `roym directory …` becomes `roym exchange …` (`sources`, `add`, `remove`, `find`, `publish`, `info`, `serve`, `publications`, `hide`, `unhide`, `status`, `memberships`) and `roym membership …` (`serve`, `member`, `credential`, `revocation`); `roym trust …` (part 1) | operators |
| B30 | 3 | Backup bundle names: `roym-membership-bundle.json`, `roym-exchange-bundle.json`; a `directory` bundle is refused by its section names, before any write | the Hub's backup screen; `roymctl roym backup` |
| B31 | 2 | `directory.reindex` (part 3: `exchange.reindex`) rebuilds the index and the windows from the cache rows, and answers `{ rebuilt }`; the `standing` field goes | operators; `roymctl` |
| B32 | 2 | A change of the publishing policy rewrites every index row's window on the next drives; until then, the current policy is applied when a row is read | publishers; searchers |
| B33 | 2 | `set-settings` accepts only the own authority in the policy; any other answers `authority-not-supported` (F1b removes this) | operators |

Not changed: the publication limits and their counting; the retention prune;
thumbnails; `shop.*` on `catalog`; the browse evaluator and its facets; the
signed record types and their verify rules; `intent.*`; every other Roym
service; the deal core; the 768 KiB page cap; `MAX_SOURCES` 8; the dispatch
time rule (D-F1a-3).

## 5. Decisions this plan makes

### D-F1a-1. Part 1 keeps the name `directory.browse`

Part 1 changes behaviour, not names. The library calls `directory.browse`
with a bare browse query, as `browse-source` does today
([browse_ops.rs:337](../../../../crates/roym_directory/src/app/browse_ops.rs#L337)).
Part 3 renames it to `exchange.search` and adds the `{ query }` wrapper (B25).
So no name changes twice.

### D-F1a-2. The library's new shape

In `crates/roym_federated_query`:

- `Source { did, pinned_issuer }`
  ([gather.rs:30-35](../../../../crates/roym_federated_query/src/gather.rs#L30))
  becomes `Source { address: String }`.
- `find(proxy, local: Option<LocalPart>, remote: &[Source], query:
  &BrowseQuery, trusted: &[TrustedIssuer], now_secs)` replaces
  `find(proxy, sources, &SearchQuery, now_secs)`
  ([lib.rs:61-66](../../../../crates/roym_federated_query/src/lib.rs#L61)).
  `LocalPart` is an already-built `BrowseOutput` with its source name. The
  client passes `None` in M08F. F5's exchange passes its own page.
  `TrustedIssuer { issuer_did, label }`.
- `build_requests` sends `directory.browse` with the query (part 3:
  `exchange.search` with `{ query }`). It sets `thumbnails: false`, because
  the client draws thumbnails from `browse-source` and the shop. It keeps
  `idempotent: true` and `FIND_SOURCE_TIMEOUT_MS`.
- `parse_single_response` parses a `BrowseOutput`. The size cap becomes
  `browse::BROWSE_CALL_CAP_BYTES` (800 KiB,
  [browse.rs:71](../../../../crates/roym_core/src/browse.rs#L71)) in place of
  `MAX_SEARCH_REPLY_BYTES` (2 MiB). It no longer cuts to
  `MAX_CHECKED_PER_SOURCE` ([gather.rs:143](../../../../crates/roym_federated_query/src/gather.rs#L143)).
- New order of work: parse every answer; build candidates; remove duplicates
  by `intent_id` (newest `issued_at_secs` wins, as `build_hits` does,
  [merge.rs:243-293](../../../../crates/roym_federated_query/src/merge.rs#L243));
  merge by round robin
  ([merge.rs:188-222](../../../../crates/roym_federated_query/src/merge.rs#L188)),
  local part first; then verify candidates in merge order. A candidate that
  verifies enters the page, until `MAX_SEARCH_RESULTS` (50). One that fails
  enters `refused`, until `MAX_REFUSED_RESULTS` (20); then stop. At most 70
  envelope checks. This is EM-19's bound.
- The want refusal (`not-an-offering`,
  [verify.rs:94-99](../../../../crates/roym_federated_query/src/verify.rs#L94))
  stays, because F1a's query is always `kind: offer`. F2 changes it.
- **Membership label** (EM-16), in a new `trust.rs` of the library. The
  signature work and the judgement are two steps (S1 splits
  `membership::evaluate`,
  [membership.rs:488](../../../../crates/roym_core/src/membership.rs#L488)):
  `verify_evidence` checks the signatures of one pair once, and `judge`
  applies one result's intent to the verified pair with no signature work.
  The page keeps one `PairChecks` table, keyed by `(member_did, issuer_did)`:
  1. Remove duplicate pairs by `(member_did, issuer_did)`; the first in page
     order stays.
  2. For a result, take the member's pairs whose `issuer_did` is trusted, in
     page order. Verify at most 2 of them (each once for the page, from the
     table), and stop at the first one whose `judge` is `Valid`. The label is
     that verdict; else the first trusted verdict.
  3. Else, when the page has a pair for the member from an untrusted issuer:
     `UnknownAuthority { issuer_did }`. It is not verified.
  4. Else: `NoCredential`.
  5. One `find` verifies at most `MAX_PAIR_CHECKS` = 70 pairs (the most
     results that are checked). A result whose trusted pair is not verified
     because the cap is reached gets
     `Verdict(Unknown { reason: "check-limit" })`, an existing verdict kind.
     So a page of hostile pairs costs at most 70 evidence checks plus 70
     envelope checks, below the 80 full checks of EM doc fact 22
     (decision D-EM-7).
  `MembershipLabel` is a new enum in `roym_core::membership`:
  `Verdict(MembershipVerdict) | UnknownAuthority { issuer_did } |
  NoCredential`, serialized with `"kind"`. The Hub and `roymctl` read it.
- `HeldEvidence` keeps `issuer_did` (the trusted issuer that judged it) in
  place of `pinned_issuer`. `held::remember` stores rows keyed
  `<issuer_did>|<member_did>`.
- `MergedHit.sources[].directory` becomes `sources[].source`.
- **What a find across sources does with the page fields** (P6 of the
  review). The merged page has no facets and no cursor. `find` refuses a
  `page.cursor` with `-32602` and `data.code = "cursor-not-supported"`, and
  clamps `page.size` to `MAX_SEARCH_RESULTS` (50). It sends `sort` on to
  each source, so each source's part is in that order, but the round-robin
  merge does not sort across sources (as today's `directory.find`). The
  Hub's find screen therefore keeps today's controls: a text box and one
  category. It shows no sort control and no facets, and it sends the default
  sort. Browsing one source keeps the full filter panel, with facets, sort
  and paging, as today. A backlog row records the gap (section 8); F3's
  personal ranking on the node is where a merged page gets one order.

### D-F1a-3. The dispatch time rule stays

`FIND_SOURCE_TIMEOUT_MS` (1 700) and `DISPATCH_HEADROOM_MS` (3 000) stay in
F1a. The EM doc replaces them with `BASE_MS + MAX_HOPS × HOP_MS` only when
budgets are built (F5). With `MAX_HOPS` 1 both give 1 700 ms. The test
`find_time_fits_the_real_sandbox_defaults`
([dual_build_parity/directory.rs:968-981](../../../../crates/roym_web/tests/dual_build_parity/directory.rs#L968))
moves with its file and is unchanged.

### D-F1a-4. The feed's read orders

The data layer reads rows in id order only (point 2.2-1).

- `since_secs = 0` (the full read): `query` with the id cursor, in
  `member_did` order (the row id is the member DID). `after_member` is the
  id cursor. `next = { since_secs: 0, after_member }`.
- `since_secs > 0` (the change read): `query` with filter
  `{ updated_at_secs: { $gte: since_secs } }` on the new numeric index, read
  all matching rows, sort in the guest by `(updated_at_secs, member_did)`,
  skip up to and including `(since_secs, after_member)`, return 100. The
  matching rows are the members that changed since the reader's last read,
  so the read is small in steady state. After an import, every row matches
  once; the reader's next full read (D-F1a-6) does not use this path.
- A page ends at 100 members, or before the member whose JSON would pass
  512 KiB. Reuse `paging::query_all_typed` and `serialized_len` from
  `browse::page`, as `fill_directory_page` does
  ([page.rs:89-130](../../../../crates/roym_core/src/browse/page.rs#L89)).
- `reload: true` when `since_secs > 0` and `since_secs < now - 30 days`.

### D-F1a-5. Status rows in `membership`

`standing.rs` moves to `crates/roym_membership/src/app/status.rs`. Changes:

- The empty-evidence branch
  ([standing.rs:193-196](../../../../crates/roym_directory/src/app/standing.rs#L193))
  writes a row with empty evidence in place of a delete.
- `rebuild_for` no longer calls `rewrite_listed_windows`. After the status
  write, it records `membership.status` with the member DID as subject
  (`AppEvents::record_event`,
  [lib.rs:208](../../../../crates/app_host/src/lib.rs#L208)), as
  `emit_card_event` does
  ([cards.rs:54](../../../../crates/roym_transaction/src/app/cards.rs#L54)).
  A failed event is ignored: the 60 s drive reads the feed anyway.
- The collection is created with the index `updated_at_secs` (numeric).
- `own_verdict` and `listed_window_for` stay only for `member.remove`
  ([synorg.rs:176](../../../../crates/roym_directory/src/app/synorg.rs#L176));
  `listed_window_for` moves to the exchange (D-F1a-6).
- Empty rows older than 30 days are deleted at the end of each
  `membership.changes` call, at most 100 per call. `membership` has no wake,
  so it prunes on read.
- A status write that would store the same evidence as the row holds keeps
  the row and its `updated_at_secs`, and records no event. So a bulk pass
  does not put every member back into the change read.
- Bulk passes: `rebuild_all` (run by `membership.import`) writes the rows
  with no event each, then records one `membership.status` event with no
  subject. The exchange treats every `membership.status` event the same: it
  only wakes the drive, which reads the own authority's feed anyway.
  `membership` has no `reindex` method; its import runs `rebuild_all`.

### D-F1a-6. The status cache in the exchange

New file `crates/roym_directory/src/app/status_cache.rs` (part 2; part 3
moves it with the crate).

- Collections `status_cache` (key `<issuer_did>|<member_did>`: `issuer_did`,
  `member_did`, `evidence`, `authority_updated_at_secs`, `read_at_secs`) and
  `authority_state` (key `<issuer_did>`: `since_secs`, `after_member`,
  `full_after_member: Option`, `last_ok_secs`, `last_error`,
  `last_full_secs`).
- `authority_state` also has `pass_started_at: Option<u64>` (the
  authority's `answered_at_secs` of the first page of the current change
  pass) and `full_read_started_secs: Option<u64>` (the exchange's own clock
  when the current full read began).
- **The cursor rule** (decision D-EM-6). A pass is the pages from a start
  until a page has no `next`.
  - The first page of a change pass asks from `(since_secs, None)` and stores
    its `answered_at_secs` in `pass_started_at`.
  - Inside a pass the reader stores the `next` it was given. When it stops
    inside a page (see the time bound), it stores the position of the last
    member it finished: `(updated_at_secs, member_did)` for the change read,
    `member_did` for the full read.
  - When the pass ends: `since_secs = pass_started_at - 60`,
    `after_member = None`, `pass_started_at = None`. Every write that
    happened after the pass started has `updated_at_secs` at or after
    `pass_started_at` on the authority's clock, so the next pass returns it,
    also when it sorts before the cursor in the same second. This replaces
    the EM doc's "last seen time minus 60 s", which misses a member written
    in the cursor's second with a smaller DID when a pass spans more than
    one drive.
  - With no `authority_state` row, or when a page answers `reload: true`:
    set `since_secs = answered_at_secs - 60` and `after_member = None`, and
    start a full read. Changes after that point come from the change read;
    everything before it comes from the full read.
  - The full read pages from `since_secs = 0` with `full_after_member`. At
    its end, delete the cache rows of that issuer that the full read did not
    return and whose `read_at_secs` is older than `full_read_started_secs`.
    A row written by the change read during the full read is kept.
  - Because passes overlap by 60 s, the same member comes back often. When
    the evidence equals the cached evidence, keep the row's evidence and
    skip the index rewrite; only `read_at_secs` is updated.
- **The time bound** (decision D-EM-5). A WASM guest call stops after
  `dispatch_epoch_timeout_secs`, 5 s by default
  ([sandbox.rs:68](../../../../crates/core/src/config/sandbox.rs#L68)). A
  wake's `timeout_ms` does not extend it
  ([service.rs:109-111](../../../../crates/app_supervisor/src/service.rs#L109)).
  So `exchange.drive` measures its own time with `clock::now_ms()` and stops
  starting new work after `DRIVE_WORK_MS` = 3 000 ms: it checks after each
  member, not only after each page. It saves the cursor after each page and
  when it stops. Work left over waits for the next drive. The 5-round limit
  stays. The wake's `timeout_ms` is 5 000, so the manifest does not promise
  more than the sandbox gives. The native build has no epoch, but it uses
  the same 3 s bound, so both builds do the same work per drive.
- `read_feed_round(host, target, issuer_did, deadline_ms)`: one page of the
  change read and, when a full read is due or running, one page of the full
  read. For each member: write the cache row, then `rewrite_listed_windows`
  for that member. `target` is `CallTarget::Dependency("membership")` in F1a
  (Q2 (a)).
- `exchange.drive`: when there are exchange settings in mode `members` (or
  `open` with authorities), and the own authority is in the policy, run up to
  5 rounds while a round returns `next` and the time bound allows. Start a
  full read when `last_full_secs` is older than 24 h or the feed said
  `reload`. Before the feed reads, finish a pending policy rewrite (see
  below), under the same time bound.
- The own authority is due on every drive. Its `last_ok_secs` is not checked
  (EM-12), so the event-woken drive always reads.
- **The publish-time read** (Q3 (a), D-EM-2). In `publish`, the admission
  check runs after `check_rate_limit`
  ([publication_ops.rs:204](../../../../crates/roym_directory/src/app/publication_ops.rs#L204),
  [:217](../../../../crates/roym_directory/src/app/publication_ops.rs#L217)),
  and a refused publish is counted in the publication log like an accepted
  one, as the EM doc says (EM doc:317, "counts against the publication
  limits"). The exchange reads `membership.status` only when the
  publisher's cache row is missing or has empty evidence, or when the
  authority's `last_ok_secs` is absent or older than `status_cache_secs`. It
  does not use the row's own `read_at_secs` for this, because the change
  feed does not return a member whose status did not change. The answer is
  stored only when its evidence is not empty, and then sets `read_at_secs`.
  An empty answer is not stored, so a stranger's refused publish writes no
  row, and each one spends one unit of the caller's publication limit. The
  limit counts the verified caller (`published_by`,
  [publication_ops.rs:328](../../../../crates/roym_directory/src/app/publication_ops.rs#L328)),
  not the offering's signer, so a fresh signing key for each call does not
  get around it.
- **A change of policy** (`set-settings` with a different `mode` or
  authority list) sets `policy_rewrite_after: Some("")` in the exchange
  settings state. The drive then rewrites the listed window of every index
  row, in key order, under the time bound, saving the key cursor, and clears
  it at the end. Until then `listed()` applies the current policy to each row
  it reads, so a switch to `members` hides non-members at once; a switch to
  `open` lists them after the rewrite.
- `set-settings` in F1a accepts only the own authority in
  `policy.authorities`: its `issuer_did` and address must equal what the
  sibling `membership.info` answers. Anything else answers `-32602` with
  `data.code = "authority-not-supported"`. F1b removes the rule.
- `listed_window_for(member, intent_id)` (replaces
  [standing.rs:300-311](../../../../crates/roym_directory/src/app/standing.rs#L300)):
  - mode `members`: the union of `membership::listed_window` over the policy
    authorities' cache rows
    ([membership.rs:562](../../../../crates/roym_core/src/membership.rs#L562));
    a missing row gives `(0, 0)`;
  - mode `open`: `(0, OPEN_LISTED_UNTIL_SECS)`, a constant below 2^53 so
    JSON keeps it exact;
  - then the exchange's own hides (D-F1a-8) cut the window.
- `listed()`, the guest-side second guard
  ([search_ops.rs:550-575](../../../../crates/roym_directory/src/app/search_ops.rs#L550)),
  reads the cache rows in place of `standing::load`. In mode `open` it
  returns true for a row inside its window.
- The page's `memberships` list holds the cached pair of each result's
  owner when its verdict is valid (EM doc:354). In F1a that is at most one
  pair per member.
- `exchange.import` does not carry the cache. At the end it starts a full
  read and runs the drive's work once, under the same 3 s bound. A small
  exchange lists again in the same call; a large one lists again over the
  next drives.

### D-F1a-7. The parity harness drives the drive

The parity harness has no wake worker. Each parity scenario that changes
membership status and then searches calls `directory.drive` (part 3:
`exchange.drive`) on the exchange once, by a local dispatch, before the
search. A helper `drive_exchange(&h)` in `fixtures.rs` does it. The substrate
and Playwright tests use the real wake and poll for at most 5 s
(`common::wait_until` or the existing poll helper in `common/roym.rs`).

### D-F1a-8. The exchange's hides

New file `crates/roym_directory/src/app/hide_ops.rs` (part 2).

- `hide { intent_id, rule, reason, until_secs? }`: find the publication of
  `intent_id`; sign a `moderation-decision` with `action: suspend`, `scope:
  { kind: "intent", intent_id }`, `member_did` = the intent's owner, by
  `sign_as_synorg` (the helper moves to `roym_core` or stays duplicated
  once; see D-F1a-9). Store it in `decisions`. Rewrite the windows of that
  intent's index rows.
- `unhide { decision_record_id, reason? }`: sign the `lift`, store it,
  rewrite.
- `decisions { intent_id? }`: list rows.
- The window cut: a pure function `hide_cut(from, until, hides, now)` in
  `hide_ops.rs`. An active permanent hide gives `(0, 0)`. A timed one raises
  `from` to its `until_secs`. It uses the same verify path as the authority's
  decisions (`membership::suspend_decisions` logic), so a test can compare.
- `publish` refuses a new version of a hidden intent with `-32602` and
  `data = { code: "hidden-by-exchange", decision }`. A withdrawn version is
  always taken.

### D-F1a-9. Shared code between `membership` and the exchange

Both sign SynOrg records (`sign_as_synorg`,
[credential_ops.rs:34](../../../../crates/roym_directory/src/app/credential_ops.rs#L34))
and both use the small JSON helpers (`put_json`, `get_json`, `ensure_coll`,
`idx`, [app.rs:112-208](../../../../crates/roym_directory/src/app.rs#L112)).
Move `sign_as_synorg` to `roym_core::signing` as `sign_synorg_record`, and
the JSON helpers to `roym_core::store` (check first whether a same-shaped
helper already exists there; `roym_obligation`'s `store.rs` has its own).
Do not copy them into the new crate: `cargo xtask check-duplication` is a
ratchet.

### D-F1a-10. One native init function

Replace the eight `init_roym_<service>` functions in
`crates/substrate/src/runtime/roym.rs` (about 45 lines each,
[:449-490](../../../../crates/substrate/src/runtime/roym.rs#L449) is one) with
one `init_roym_service(shared, registry, service, make_native)` where
`make_native` builds the `Arc<dyn NativeService>` from the factory. Do this
first, in part 2's first step, with no other change. It also lowers the
duplication percent (record the new value, ratchet rule). The owner list
([:126-136](../../../../crates/substrate/src/runtime/roym.rs#L126)) becomes
a loop over `services::ALL`.

Every native factory today is built with the node's event bus
(`.with_event_bus(shared.event_bus().clone())`, eight times in
`runtime/roym.rs`, for example
[:470](../../../../crates/substrate/src/runtime/roym.rs#L470)). The one
generic function keeps that line, so `membership`'s event reaches the wake
worker in the native build too. The parity harness builds every factory with
its bus already
([helpers.rs:978-992](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L978)).

### D-F1a-11. The parity wiring is table-driven

Before part 2 adds a service, change `helpers.rs` and `native_wiring.rs` so a
service is one row in one table (`name`, wasm path, native constructor), and
`NativeDriver`, `wire_invoke`, `wasm_paths`, `native_factories` and the
`wire!` list read that table. The second SynOrg (`directory2`) becomes one
more row with a name suffix. The goal: `helpers.rs` gets shorter in this step,
and part 2 and part 3 add one row each. Lower its entry in
`xtask/oversized-test-files.txt` to the new count.

### D-F1a-12. Method names after part 3

| Today | After |
| --- | --- |
| `directory.settings`, `.set-settings` | `membership.settings`, `.set-settings` (authority fields) and `exchange.settings`, `.set-settings` (index fields and policy) |
| `directory.info` | `membership.info` and `exchange.info` |
| `member.*`, `credential.*`, `revocation.*` | same names, on `membership` |
| `directory.standing` | `membership.status` |
| — | `membership.changes` |
| `directory.publish`, `.unpublish`, `.publications`, `.limits`, `.set-limits`, `.reindex` | `exchange.*` |
| `directory.browse` | `exchange.search` |
| `directory.search` | gone (part 1) |
| `directory.browse-source`, `.shop-browse`, `.shop-call`, `.add-source`, `.remove-source`, `.sources`, `.probe-info`, `.find`, `.run-envelope`, `.memberships`, `.publish-to-source` | `exchange.*` |
| `directory.check-standing` | `exchange.check-status` |
| — | `trust.list`, `.add`, `.remove` (part 1) |
| — | `exchange.hide`, `.unhide`, `.decisions`, `.drive` (part 2) |
| `directory.export`, `.import`, `.ping`, `.signing-status`, `.install-signing-certificate` | `membership.*` and `exchange.*` |
| — | `inbox.ping` |

Route rows: `membership.` would also route `membership.changes`. So
`membership` gets exact rows for its person-facing names, as `obligation`
does ([router.rs:64-87](../../../../crates/roym_core/src/router.rs#L64)), plus
the prefixes `member.`, `credential.`, `revocation.`. `exchange` gets exact
rows for every name except `exchange.drive`, and `exchange.search`,
`.info` and `.publish` are routed too (the owner's own Hub searches its own
exchange). `trust.` is a prefix. `inbox.ping` is one exact row. The test
`no_prefix_is_a_prefix_of_another` stays true.

### D-F1a-13. Story 90

New `crates/substrate/tests/e2e/demo/90-roym-exchange.spec.ts`, in the Hub,
on the demo nodes that story 70 already sets up:

1. Bob opens the SynOrg screen and sets up Membership and Exchange with one
   button.
2. Bob issues Alice a credential. Alice publishes an offering to Bob's
   exchange.
3. Carol opens Exchanges, adds Bob's exchange, sees the offer of Bob's
   guild, and ticks it.
4. Carol searches and finds Alice's offering, labelled as a valid member.
5. Carol removes the guild from Trusted authorities and searches again. The
   label says "unknown authority".

It shows the working path only. It reuses `hub-helpers.ts`
(`ensureOwnSynOrg`, `publishListing`, `findListingHit`), renamed in part 3.
Story 70 keeps its shop steps and moves to the new names and the trust tick.

### D-F1a-14. Living docs per part

AGENTS.md says to update the living docs in the same change (Mandatory
Living-Docs Close-out). The EM doc's Close-out lists them for the end of M08F
(EM doc:860-869). Since `directory` disappears in F1a, its statements become
false in F1a. So each part fixes the statements it makes false (section 9).
The parts of the close-out that are about wants, matching and friends stay
for F2 to F5.

### D-F1a-15. Where the new code goes

| New code | File |
| --- | --- |
| `verify_evidence`, `VerifiedEvidence`, `judge` (the split of `evaluate`) | `roym_core/src/membership.rs` (618 lines; the split adds about 40) |
| `MembershipLabel`, `MembershipPair`, `PairChecks` | new `roym_core/src/membership/label.rs` |
| `TrustedAuthority`, the `trust.*` inputs and outputs | new `roym_core/src/method/trust.rs` |
| `AuthoritySettings`, the `membership.changes` input and output, `membership.info` output | new `roym_core/src/method/membership.rs` |
| `PublishingPolicy`, the exchange's settings, the hide inputs and outputs | `roym_core/src/method/directory.rs` (115 lines); part 3 renames it to `method/exchange.rs` |
| The library's label function | new `roym_federated_query/src/trust.rs` |
| `roymctl roym trust list\|add\|remove` (part 1) | new `apps/roymctl/src/commands/roym/trust.rs`. Today's `trust.rs` (credential, standing and memberships handlers) is renamed to `credential.rs` first, in its own commit, with no change |
| `roymctl roym membership …` (part 2) | new `membership.rs`; the member, credential and revocation handlers move there from `directory.rs` and `credential.rs` |
| `roymctl roym exchange status\|memberships` (part 3) | `directory.rs` becomes `exchange.rs`; `standing` and `memberships` move there from `credential.rs`, which is then deleted |

Routing note for part 2: the prefix row `directory.` still reaches
`directory.drive` from an owner call. That is harmless: the drive is
idempotent and bounded. Part 3's exact rows leave `exchange.drive` out.

## 6. Step-by-step changes

Each step builds, and its tests pass, before the next starts. Run
`mise run build:roym` before any parity run. Every step that adds or renames a
method updates `contract.rs`
([contract.rs:134-151](../../../../crates/roym_web/tests/method_contract/contract.rs#L134):
`table.len() == 39` today), the golden shapes
(`UPDATE_METHOD_SHAPES=1`, [shapes.rs:88-103](../../../../crates/roym_web/tests/method_contract/shapes.rs#L88)),
the router test, and runs
`cargo nextest run -p syneroym-roym-web --test method_contract`. Every step
that changes Hub strings changes `en.ftl` and `hi.ftl` together.

### Part 1: one query and trusted authorities (PR 439, first stage)

**S0. Checks before code.** On the branch tip, paste in the first commit
message:
- the component sizes at the base, from one build folder
  (`ls -l target/wasm32-wasip2/release/syneroym_roym_*.wasm` after
  `mise run build:roym`);
- `rg -n 'SearchQuery|directory\.search|pinned_issuer|issuer_did' crates apps --type rust -g '!bindings.rs' -g '!.claude'`
  (every place part 1 changes);
- `rg -n 'directory\.(find|check-standing|add-source|memberships)' crates/roym_web/ui/src crates/substrate/tests`.

**S1. `roym_core`: types.** Split `membership::evaluate` into
`verify_evidence(evidence, issuer, member_did, now) -> VerifiedEvidence`
(all signature checks, once) and `judge(&VerifiedEvidence, CheckInput) ->
MembershipVerdict` (scope, area, categories, time windows; no signature
work). `evaluate` stays as the two calls in a row for its existing callers,
so their results do not change. `membership::MembershipLabel` and
`MembershipPair { member_did, issuer_did, evidence }` in
`membership/label.rs` (D-F1a-15). `BrowseOutput.issuers`
becomes `memberships: Vec<MembershipPair>` (skip when empty);
`fill_directory_page` counts one pair per entry (rename the JSON overhead
constants). Remove `SearchQuery`, `SearchHit`, `SearchOutput` and
`MAX_HITS_PER_QUERY`. Keep `AreaMatch` and `SourceError` (they move to
`roym_core::browse` in part 3). Tests T1 (part), T6, T57, and the edits in
`method/tests/directory.rs`
([:90](../../../../crates/roym_core/src/method/tests/directory.rs#L90) and
:129 go).

**S2. The library.** D-F1a-2. Rewrite `gather.rs`, `verify.rs`, `merge.rs`;
add `trust.rs`. Move the tests in `src/tests/` to the browse fixtures
(`canned_search_hit` → `canned_browse_result`, `helpers.rs:465`). Tests T2,
T3, T4, T5, T6, T7, T58.

**S3. `directory`: server half.** `directory.search` and
`search_ops::search` go. `directory.browse` fills `memberships`. The page
tests move to the new field. Tests T1.

**S4. `directory`: client half.** `trust.rs` module with `trust.list`,
`.add { address }` (the authority's address, which in part 1 is the
exchange's; it calls `directory.info` there and stores `{ issuer_did,
address, name }`; at most 16), `.remove { issuer_did }`. The row key
is `issuer_did`: a second `add` for the same issuer replaces the address,
and never makes a second row. So `check-status { issuer_did, … }` always
names one row. `SourceRow.issuer_did` goes, and so does the pin logic of
`add_source`
([client_sources.rs:193-203](../../../../crates/roym_directory/src/app/client_sources.rs#L193)).
`client_find::find` takes `BrowseQuery` and the trusted list.
`browse_source` judges each result with the library's `label`
([browse_ops.rs:378-415](../../../../crates/roym_directory/src/app/browse_ops.rs#L378)),
and `load_pinned_issuer` goes. `check_standing` becomes `check_status`
(Q4 (a)). `held_memberships` is keyed by issuer. Route row `trust.`.
Schema version 11. Tests T8, T9 and the parity edits below.

**S5. Parity and contract tests.** `directory_find.rs`,
`directory_extension.rs` (under Q5 (a) the file goes; under Q5 (b) it moves
to the browse query), `search_scripts.rs` (search by text through
`directory.browse`), `trust*.rs`, `browse_canned.rs`. The ceiling test
(`directory_find.rs:411`) becomes T9: 8 sources, each a full browse page
with full evidence, on the WASM build.

**S6. Hub, `roymctl`, e2e and demo.** Hub: `directory/search.ts` sends
`{ query }` with the text and the one category (D-F1a-2: no sort control, no
facets, no next page); `directory/membership.ts` reads
`MembershipLabel` (the words `membership-issuer-pinned`,
`-unrecorded`, `-reason-issuer-changed`, `-reason-issuer-not-pinned` go;
`membership-unknown-authority` and `membership-no-credential` are new); a
Trusted authorities list on the Directory tab, with the offer after adding a
source (Q16 of the EM doc). The offer shows the authority's full DID and its
name, and says that the name is what the authority reports about itself; the
person ticks to confirm. In part 1 the name comes from the exchange's
`directory.info`; in part 2 from the authority's own `membership.info`. `roymctl`: `roym trust list|add|remove`, `find`
with `--category` once and `--size`, `standing --issuer --member`, `add`
without `--issuer`. Substrate: `roym_trust_e2e.rs`, `roym_directory_e2e.rs`,
`roym_browse_e2e.rs`, `common/roym_flow.rs` add a trust row where they read a
valid label. Playwright: `roym-trust.spec.ts`, `roym-hub.spec.ts` and story
70 tick the authority. Tests T45 (part 1 form). Close-out of part 1 (section
9).

### Part 2: `membership` splits out (PR 439, second stage)

**S7. Refactors with no behaviour change.** D-F1a-10 (native init),
D-F1a-11 (parity table), D-F1a-9 (shared helpers). Run the full parity and
substrate suites. Record the lower duplication percent and the lower
`helpers.rs` count.

**S8. The `membership` crate, added beside `directory`.** This step only
adds. `directory` keeps its own authority code, collections and routes, so
it still builds and every existing test passes. Copy the crate frame of
`roym_obligation` (Cargo.toml, `lib.rs`, `guest.rs`, `native.rs`,
`wit/world.wit` with package `syneroym-roym:membership@0.1.0`, `wit/deps` as
in the other crates). Copy (do not move yet) `credential_ops.rs`,
`moderation_ops.rs`, `standing.rs` → `status.rs`, and the authority part of
`synorg.rs` (settings, info, members). Add `changes.rs` (D-F1a-4), the event
and the bulk rule (D-F1a-5), `membership.info.address`, `export`/`import` of
its five collections, the codes `no-authority` (B20) and
`scope-not-supported` (B19). Wire table: three rows (B11). Route only the
exact `membership.*` rows in this step; `member.`, `credential.` and
`revocation.` still route to `directory`. `services::MEMBERSHIP`, `ALL` and
`SIBLINGS` grow; `roym.toml` `[services.membership]` (`public`,
`topology_visibility = "open"`, no `depends_on`, health check); `web`'s
`depends_on` (its edge comes from the `SIBLINGS` loop, not from
`ROYM_BINDINGS`); the substrate feature and init row; `mise.toml:63`;
`xtask/src/main.rs:155-164`; `test_constants.rs`; the parity table row; the
signing lists (point 2.2-8). The copy raises the duplication percent for one
step; S9 removes it, and `mise run verify` runs only at the end of the part.
New parity scenarios go in a new `dual_build_parity/membership.rs`. Tests
T10 to T13, T15, T16, T18, T19, T52.

**S9. `directory` reads the cache; the authority methods change owner.** In
this one step: remove the authority code and collections from `directory`;
route `member.`, `credential.` and `revocation.` to `membership`; move the
old `directory.standing` scenarios out of `dual_build_parity/directory.rs`
into `membership.rs` (T14), and lower that file's line in
`xtask/oversized-test-files.txt`. Add `status_cache.rs` (D-F1a-6: the cursor
rule, the time bound, the policy rewrite), the settings split with `policy`
and `status_cache_secs` (B12), the policy rule for F1a
(`authority-not-supported`), admission by policy after the rate limit (B13,
B14), the publish-time read (Q3 (a)), `directory.drive` and the wake in
`roym.toml` (`every_secs = 60`, `on_events = ["membership.status"]`,
`timeout_ms = 5000`), `depends_on = ["catalog", "membership"]` (Q2 (a)),
`ROYM_BINDINGS` gains `(directory, membership)` only (part 3: `exchange`),
`no-exchange` (B20), and `info` with `policy` (B21). `directory.reindex`
rebuilds the index from the publications and the windows from the cache
rows, and answers `{ rebuilt }` (B31). The client half moves to the
authority's own service. The input of `trust.add { address }` is always the
address of the authority: in part 1 that is the exchange's address, because
`directory` is the authority; in part 2 the Hub takes it from the
exchange's `info.policy.authorities[].address` (B21). `trust.add` calls
`membership.info` at that address and stores the row `{ issuer_did,
address, name }`, where `address` is the authority's own address, never the
exchange's; `trust.list` shows the DID, the name and the address. It pins
the `issuer_did` and name it reports; `check-status` calls `membership.status`
at the trusted row's address. New parity scenarios go in a new
`dual_build_parity/directory_status.rs` (part 3 renames it
`exchange_status.rs`); `directory.rs` gets no new line. Tests T17, T20 to
T26, T51, T53 to T56.

**S10. Hides.** D-F1a-8. Tests T27, T28.

**S11. Backup split.** `membership` and `directory` bundles (B22). No two
services share a section name: `membership` names its sections
`authority_settings` and `authority_decisions`; the exchange names its
`exchange_settings` and `hide_decisions`. Each import already refuses an
unknown section and a wrong schema version before its first write
([backup.rs:82-94](../../../../crates/roym_directory/src/app/backup.rs#L82)),
and every export writes all its sections, also when empty. So a bundle of the
wrong service is refused before any row is written, with no new manifest
field. The
Hub's BUNDLES list
([backup.ts:8-50](../../../../crates/roym_web/ui/src/screens/backup.ts#L8)),
`roymctl`'s `EXPORT_SERVICES` and `IMPORT_ORDER`
([backup.rs:37-42](../../../../apps/roymctl/src/commands/roym/backup.rs#L37);
`membership` before `directory`, so the exchange's first read after import
finds the rows), `roym_restore_e2e.rs:31-71`. Tests T29, T36 (part 2 cases).

**S12. Hub, `roymctl`, e2e and demo.** SynOrg screen: a Membership part
(`membership.settings`, members, credential panel without the listing field)
and the directory part (settings with policy, publications, hidden intents).
One "Set up both" button calls `membership.set-settings`, then
`membership.info` for the address, then the directory's `set-settings` with
mode `members` and the own authority. `roymctl`: `roym membership serve`,
`roym membership member|credential|revocation …` (moved from
`roym directory member …` and `credential …`), `roym directory serve` fills
the own authority or needs `--open`, `roym directory hide|unhide`. Tests
that revoke and then search poll (point 2.2-5). Close-out of part 2.

### Part 3: `directory` becomes `exchange` (second PR)

**S13. Rename the crate.** `git mv crates/roym_directory crates/roym_exchange`;
package `syneroym-roym-exchange`; WIT package
`syneroym-roym:exchange/api@0.1.0`; `services::EXCHANGE`; every method of
D-F1a-12; `exchange.search` takes `{ query }` (B25); the library's request
name; `NativeExchange`; the key name (point 2.2-7); `ThumbSource::Exchange`
(B27); constants `DIRECTORY_*` in `roym_core` renamed to `EXCHANGE_*`; move
`roym_core::directory` items to `roym_core::exchange` and
`roym_core::method::exchange`; `DIRECTORY_SCHEMA_VERSION` goes (each crate
keeps its own). Every list of S8 again. Split
`dual_build_parity/directory.rs` (981 lines) into `exchange.rs` and
`exchange_publish.rs`, each under 800, and remove its line from
`xtask/oversized-test-files.txt:19`. Rename `directory_find.rs`,
`directory_compat.rs`, `contract_directory.rs`, `contract_browse_directory*.rs`,
`shapes_directory.rs` and the 45 `method_shapes/directory_*.json`
(regenerate).

**S14. The `inbox` shell.** `crates/roym_inbox`: frame as S8, `inbox.ping`
and `status` only, empty wire table, `public`, no `depends_on`, no
mailbox in `roym.toml` (F4 adds `mailbox_methods`). Every list of S8.
`exchange`'s `depends_on` stays `["catalog", "membership"]`; F4 adds
`inbox`.

**S15. EM-3 checks.** T42 (source scan), T43 (`cargo metadata`), T18 for
`inbox`.

**S16. Hub.** Tab `exchanges` (`main.ts:209`, `main.ts:177`,
`navigation.ts:29`, `navigation.test.ts:13`); the 75 `directory-*` ids become
`exchanges-*` or are removed, in both catalogs; every file of the EM doc's
list (EM doc:624); `enrolment.ts`; the backup labels.

**S17. `roymctl`.** `roym exchange …` and `roym membership …` (B29);
`roym/tests.rs` parse tests; `find_roym_service(…, "exchange")`
(`roym/tests.rs:204-207`).

**S18. e2e and demo.** `node-boot.ts:38`, `global-setup.ts:153,188`
(`ROYM_EXCHANGE_DID`, and `ROYM_MEMBERSHIP_DID`), `hub-helpers.ts`,
`roym-hub.spec.ts`, `roym-trust.spec.ts`, `20-roym-setup.sh:36`,
`30-roym-client.sh:80-83,153`, stories 40, 50, 60, 70, 80, 81; new story 90
(D-F1a-13). The developer guide's tagged blocks change in the same commit as
`30-roym-client.sh` (point 2.2-2).

**S19. Guard, docs and close-out.** T40; the backlog links (point 2.2-13);
the living docs (section 9); the change docs (section 9).

## 7. Tests and checks

### 7.1 Tests

Unit tests live beside the code (`<file>/tests.rs` or `tests/<topic>.rs`).
"Both builds" means a parity scenario in `crates/roym_web/tests/dual_build_parity/`.

| Id | Part | Where | What it shows |
| --- | --- | --- | --- |
| T1 | 1 | `roym_core/src/browse/tests/page.rs` | `fill_directory_page` adds each member's pair once, counts it against 768 KiB, and drops it with its last result |
| T2 | 1 | `roym_federated_query/src/tests/find.rs` | the request frame is `directory.browse` (part 3: `exchange.search` with `{ query }`), `thumbnails: false`, `FIND_SOURCE_TIMEOUT_MS`, one `call_all` |
| T3 | 1 | `…/tests/merge.rs` | round robin across 8 sources; duplicates removed before verify; the local part first |
| T4 | 1 | `…/tests/verify.rs` | at most 70 envelope checks: 50 good after 20 bad stop; 50 good stop; a source with 50 results is no longer cut to 10 |
| T5 | 1 | `…/tests/trust.rs` | label: trusted issuer's verdict; `unknown-authority`; `no-credential`; an untrusted pair is never verified (count verify calls); at most 2 trusted pairs verified for one member, stopping at the first `Valid`; past 70 pair checks a result gets `Unknown { reason: "check-limit" }` |
| T6 | 1 | `roym_core/src/membership/tests.rs` | `MembershipLabel` JSON shape |
| T7 | 1 | `…/tests/trust.rs` | two pairs for one member, one trusted: the trusted one decides; a member with 30 results has each pair verified once per page, and `judge` runs 30 times; duplicate `(member_did, issuer_did)` pairs count once |
| T8 | 1 | both builds, `trust.rs` | `check-status` calls the trusted authority's status method and labels revoked after a revocation; an issuer not on the list is `-32602` |
| T9 | 1 | both builds, `directory_find.rs` | the ceiling: 8 full browse pages with full evidence on the WASM build under the default instruction limit; 50 hits; labels valid for the trusted issuer (EM-19). A second case: one hostile source puts 16 pairs, one for each trusted issuer, on every result; the find completes on the WASM build, and the labels are right up to the cap |
| T10 | 2 | `roym_membership/src/app/changes/tests.rs` | change read order `(updated_at_secs, member_did)`; `next` continues inside one second; 100 per page; a write with unchanged evidence keeps `updated_at_secs` |
| T11 | 2 | same | the 512 KiB cut with members at the evidence cap (4 credentials, 8 decisions) |
| T12 | 2 | same | full read in `member_did` order; an empty row is returned with empty evidence |
| T13 | 2 | same | `reload: true` for a `since_secs` older than 30 days; empty rows older than 30 days are pruned |
| T14 | 2 | both builds | `membership.status` answers the same evidence and caps as `directory.standing` did (the old scenarios, renamed) |
| T15 | 2 | both builds, `wire_origin.rs` | `membership.changes` from a verified wire caller answers `-32013`; a local call answers |
| T16 | 2 | `roym_membership/src/app/status/tests.rs` | one `membership.status` event per status write, after the write (TestHost event list) |
| T17 | 2 | both builds | authority settings only: `membership.info` answers; the exchange's publish answers `no-exchange` |
| T18 | 2, 3 | every `roym_membership` and `roym_inbox` unit test module | a shared `assert_no_outbound(&host)` at the end: `last_call()` is `None` and `tracked_calls()` is empty |
| T19 | 2 | `roym_membership` | `member.suspend` with scope `intent` answers `scope-not-supported`; without a scope it is `membership` |
| T20 | 2 | both builds | mode `members`, own authority: a valid member publishes; a non-member gets `not-admitted` with `verdicts` |
| T21 | 2 | `status_cache/tests.rs` | the union of windows; a missing cache row gives `(0, 0)` |
| T22 | 2 | both builds | `set-settings` without `policy` answers `-32602` |
| T23 | 2 | both builds | mode `open`: a verified non-member publishes; a result has no pair |
| T24 | 2 | both builds | revocation, then `drive_exchange`: the offering is gone from the search; credential again, then drive: it is back |
| T25 | 2 | both builds | Q3 (a): credential, then publish with no drive in between: admitted |
| T26 | 2 | `exchange` unit test | a search makes no call (`last_call()` is `None`) |
| T27 | 2 | both builds | hide: gone from search; republish answers `hidden-by-exchange`; withdraw taken; unhide: back |
| T28 | 2 | `hide_ops/tests.rs` | `hide_cut` for permanent, timed, lifted and expired hides |
| T29 | 2 | both builds, `bundles.rs`; `roym_restore_e2e.rs` | each bundle carries only its own collections; after restore a small exchange lists again in the same call; a larger one lists again after the next drives (`drive_exchange` in parity, a 5 s poll in e2e) |
| T30 | 2 | `roym_core/src/router.rs` tests | `membership` in `SIBLINGS`, `manifest_depends_on_equals_siblings`, the `depends_on` edges, `membership.changes` not routed |
| T31 | 2 | `crates/substrate/src/runtime/roym/tests.rs` | `ROYM_BINDINGS` equals the manifest |
| T32 | 3 | both builds | exchange settings only: `membership.info` answers `null`; `credential.issue` answers `no-authority` |
| T33 | 3 | `method_contract/contract.rs` | every listed method is dispatched, and answers off the node as its wire rule says, for all three tables |
| T34 | 3 | both builds | a wire method ignores an unknown field; a local method refuses it with `-32602` |
| T35 | 3 | both builds | `exchange.search { query, hops: 1, extra: 1 }` answers the same as `{ query }` |
| T36 | 2, 3 | both builds | a wrong-service bundle is refused before the first write, by its section names: an old `directory` bundle into `membership` and into the exchange, a `membership` bundle into the exchange, and an exchange bundle into `membership`; the target's rows are unchanged |
| T40 | 3 | `method_contract/old_record_word.rs` pattern, new `old_service_word.rs`; Hub `old_service_word.test.ts` | no method name, shape file name or value, production wire string, or Hub string id or value says "directory"; the repository has no `services::DIRECTORY` or `roym:directory` |
| T41 | 3 | both builds | `directory.ping` answers `-32601` locally |
| T42 | 3 | `xtask` check `check-outbound-calls`, in `GATES` | the EM-3 source scan: non-test `src/` of each `roym_*` crate except `roym_exchange`, `roym_obligation`, `roym_federated_query`; skips `bindings.rs`, `roym_core::testing`, `tests` modules; matches `CallTarget::Service` and bare `Service(` in a file that imports `CallTarget`. A unit test feeds it a file with each form |
| T43 | 3 | same xtask check | only `syneroym-roym-exchange` depends on `syneroym-roym-federated-query` (`cargo metadata`) |
| T44 | 2 | `crates/substrate/tests/roym_exchange_e2e.rs` (part 2: `roym_trust_e2e.rs`) | one node: revocation removes the offering from search within 5 s, through the real wake |
| T45 | 1, 3 | `roym_trust_e2e.rs`; `roym-trust.spec.ts` | two nodes: a valid label only after the trust tick; `unknown-authority` after removal; `check-status` shows a revocation |
| T46 | 3 | `roym_restore_e2e.rs` | full restore with the new bundles |
| T47 | 3 | `apps/roymctl/src/commands/roym/tests.rs` | `roym exchange serve` without `--open` on a node with no authority settings is an error |
| T48 | 3 | `demo/90-roym-exchange.spec.ts` | story 90 (D-F1a-13) |
| T49 | all | `i18n/catalog.test.ts` | the existing parity and unused-id tests pass |
| T50 | 2 | `screens/synorg_members.test.ts` | the suspend form sends no scope and has no listing field |
| T51 | 2 | both builds, `directory_status.rs` | a policy switch: `open` to `members` hides a non-member's offering at once; `members` to `open` lists it after one drive |
| T52 | 2 | both builds, `events.rs` | `credential.issue` records one `membership.status` event in both builds; `membership.import` records one event with no subject |
| T53 | 2 | `status_cache/tests.rs` | the cursor rule: two change reads in the same second with a smaller `member_did` written between them, and the member comes back in the next pass; a full read does not delete a row the change read wrote during it; unchanged evidence writes no cache row and no index row |
| T54 | 2 | both builds, `directory_status.rs` | the time bound: the own authority has 3 000 members and the cache is empty; on the WASM build each drive call ends under 5 s, the cursor moves on every call, and after enough calls every member is cached |
| T55 | 2 | both builds, `directory_status.rs` | 100 refused publishes from one verified caller, each signed by a fresh key: no cache row is written, and the publication limit refuses the caller as for accepted publishes |
| T56 | 2 | both builds | `set-settings` with an authority other than the own one answers `authority-not-supported` |
| T57 | 1 | `roym_core/src/membership/tests.rs` | `evaluate` equals `judge(verify_evidence(…))` on every existing fixture; `judge` takes no envelope string, so it cannot check a signature |
| T58 | 1 | `roym_federated_query/src/tests/find.rs` | `find` refuses `page.cursor` with `cursor-not-supported`, clamps `page.size` to 50, and sends `sort` on to each source |

### 7.2 Checks

- `mise run verify`, all gates, no `--skip`, at the end of each part.
- `cargo nextest list` shows every T-name of the part (an unwired
  `tests.rs` was an M08E finding).
- `python3 .github/scripts/check-planning-refs.py`.
- `cargo dupes report` filtered to the changed files (AGENTS.md recipe);
  section 7.4.
- `mise run demo` at the end of parts 1 and 3.

### 7.3 How F1a avoids the kinds of findings in earlier reviews

| Earlier finding | What F1a does |
| --- | --- |
| The client's checking cost (F0 P1) | merge first, verify at most 70 (D-F1a-2); T4, T9 |
| The EM-3 scan is easy to get around (F0 P11) | three checks, the scan in `GATES` (T42, T43, T18) |
| The list of name places is incomplete (F0 P16) | S0 greps; S13 to S18 name every file from the survey; the guard T40 |
| F1a needs the status cache (F0 P17) | built in part 2 (D-F1a-6) |
| No default policy (F0 P18) | T22, T47 |
| Two screens change with the hide move (F0 P21) | S12, T50, point 2.2-9 |
| Expensive work on a stranger's wire call (E4b P19, R15) | `exchange.search` and `membership.status` make no call (T26, T18); `membership.changes` is local-only in F1a (T15) |
| Full scans on every drive (E3 R7; E4b R10) | the drive reads one feed page per round from the index on `updated_at_secs`; the full read runs once a day |
| An index written after its fence (E4a R10) | the cache row is written before the index rewrite; a crash leaves an old window that the next read fixes, as today's rebuild does |
| Loss across export and import (E4b R17) | T29: each bundle's sections, and the full read after import |
| Size not planned (E4a CR4; E4b R2, R16) | section 7.4, with stop values |
| Copied helpers (E4b R9, R21) | D-F1a-9, D-F1a-10, D-F1a-11 |
| An unwired `tests.rs` (E4a R1) | `cargo nextest list` per part |
| Imports with `::` chains (E1 R4 and many more) | grep added lines before each commit |
| i18n ids unused or missing (E3 R26) | T49 |
| status.md evidence overwritten (E1 R12) | append, never replace |

### 7.4 Size

**The slice.** The survey found the `directory` name, a `directory.*`
method or the crate in about 120 files outside `crates/roym_directory`: 25
Hub source and test files, 9 `roymctl` files, 21 parity files, 8 contract
files and 60 golden shapes, 8 substrate test files, 15 Playwright files,
plus the manifest, `services.rs`, `router.rs`, the substrate wiring, `mise.toml`,
`xtask` and AGENTS.md. That is the reason for Q1.

**Components.** Base (built 2026-12-15, re-measure in S0):
`directory` 1 991 861 bytes, `obligation` 2 115 018, `scheduling` 722 991
(the smallest service with a full frame). Expected after part 3:
`membership` about 0.9 to 1.2 MB, `exchange` about the size of `directory`
today ±10 %, `inbox` about 0.7 MB (the frame alone). So the node's Roym
components grow by about 1.6 to 2.0 MB in all, and two more instances run.
Stop and tell the owner if `exchange` grows more than 15 % over `directory`,
or `inbox` passes 0.9 MB.

**Hub.** Main script about +3 KB `gzip -9` (the trust list; the SynOrg
screen is in its chunk). Net strings: about 75 renamed, about 15 new, about
10 removed.

**Files near the limit** (lines on this base):

| File | Lines | Plan |
| --- | --- | --- |
| `crates/substrate/src/runtime/roym.rs` | 715 | D-F1a-10 first; then about 480 |
| `crates/roym_web/tests/dual_build_parity/helpers.rs` | 1 145 (capped) | D-F1a-11 first; must end lower |
| `crates/roym_web/tests/dual_build_parity/directory.rs` | 981 (capped) | part 2 adds no line: new scenarios go in `membership.rs` and `directory_status.rs`, and S9 moves the `standing` scenarios out (lower the cap); split in S13, entry removed |
| `crates/roym_web/tests/dual_build_parity/trust_harness.rs` | 800 | no new code; the ceiling fixtures move to browse pages in place |
| `crates/roym_web/tests/method_contract/contract.rs` | 765 | the per-service tables move to `contract_membership.rs` and `contract_exchange.rs` |
| `crates/substrate/tests/common/roym.rs` | 795 | only list edits; new helpers in `common/roym_exchange.rs` |
| `crates/roym_web/tests/dual_build_parity/fixtures.rs` | 762 | `WIRE_REFUSED_VERBS` grows by two; `drive_exchange` goes in `fixtures/exchange.rs` |
| `crates/roym_directory/src/app/publication_ops.rs` | 685 | admission moves to `admission.rs`; `require_member` goes |
| `crates/roym_directory/src/app/search_ops.rs` | 682 | `search` goes (about −100); `listed` and `rewrite_listed_windows` move to `status_cache.rs` |
| `crates/roym_federated_query/src/tests/helpers.rs` | 572 | browse fixtures replace search fixtures in place |
| `crates/roym_web/ui/src/screens/directory.ts` | 725 | not Rust; the trust list in `screens/trusted_authorities.ts` |

**Duplication.** D-F1a-9 and D-F1a-10 should lower the percent. Record the
new value in `xtask/src/duplication.rs` (ratchet rule).

## 8. Deferred backlog

Rows to add, move or change in [deferred-backlog.md](../../deferred-backlog.md):

- Move to "Recently resolved" when PR 439 merges (part 1): "The federated query
  library runs only `directory.search`"; "`directory.search` has no answer
  byte cap" (the method is gone); "A search reply repeats one issuer's full
  evidence once per hit" (pairs are once per member); "The issuer pin is
  trust-on-first-use …" changes: the pin moves to the trust list, still
  trust on first use, so edit the row, do not close it.
- Change when PR 439 merges (part 2): "A crash between the standing write and the
  index rewrite leaves a stale listed window" (the rewrite now follows a
  feed read; a crash is repaired by the next read); "`standing::rebuild_for`
  is an unguarded read-then-write" (moves to `membership`, same gap).
- Change when the second PR merges (part 3): every row of section 11 whose source link
  points into `crates/roym_directory` (point 2.2-13). Rename the section
  title "Roym Directory" to "Roym exchange and membership".
- New (Q5 (a)): "The browse query cannot filter by `open_to` or by
  extension". Target F3 for `open_to` (EM doc question 12), TBD for the
  extension. It replaces the row "The directory cannot search for listings
  with no extension", which then has no method to name.
- New: "`membership.changes` sorts the change read in the guest" (D-F1a-4):
  a change window with very many rows (after an import) is read whole for
  each page. Target TBD. Source `changes.rs`.
- New: "The feed's empty rows are pruned only on read" (D-F1a-5). Target TBD.
- New: "Every node runs `exchange.drive` every 60 s, also with no exchange
  settings" (B17). Target TBD; the drive returns at once.
- New: "A find across exchanges has no facets, no sort across sources and no
  next page" (B5b). Target F3 (personal ranking on the node orders the
  merged page). Source `roym_federated_query/src/lib.rs`.
- New: "The first change reads after a `membership.import` or a large
  rebuild are slow" (D-F1a-6, the time bound): the drive catches up over
  several calls. Target TBD.
- Unchanged: "Forward searches more than one hop" and "The host does not
  enforce which services call other nodes" (EM-3's checks are the
  convention's guard).

## 9. Living docs and the change docs at close-out

Each part updates what it makes false (D-F1a-14).

- **Part 1:** `docs/developer-guide.md`, the "Build a Roym client" search
  part: `directory.find` takes the browse query; the trust list; and the
  browse paragraphs
  ([developer-guide.md:1869-1871](../../../developer-guide.md)), where
  `directory.browse` "sends each page issuer's membership evidence once in
  `issuers`" becomes the `memberships` list. `docs/roym-integrated-experience-spec.md`:
  search (D1) uses the filter panel; trusted authorities; the two labels.
  `docs/system-requirements-spec.md` `[DIR-SYN]` "Pinned Directory Sources"
  becomes trusted authorities. `docs/TERMINOLOGY.md`: "trusted
  authorities".
- **Part 2:** `docs/system-architecture.md`: the `membership` service, the
  feed, the event, the exchange's drive; who calls other nodes. AGENTS.md:
  the services paragraph (point 2.2-12), `membership` in the service list.
  `docs/TERMINOLOGY.md`: membership authority, membership status, status
  cache, publishing policy. The developer guide's ports and services lists.
- **Part 3:** every remaining "directory" service statement in the five
  living docs, including the thumbnail source value `"directory"` in the
  developer guide's browse paragraphs, AGENTS.md (crate names, the `exchange` and `inbox` services),
  `docs/demo/demo.md` (the directory steps, story 90), the integrated
  experience spec's Hub tabs.
- **EM doc:** the Test cells of the rows in section 3.1; the Deviations of
  section 2.3; the Tasks box of F1a (and the move of EM-17 and part of EM-13
  from F1b, Q3 and Q4); the front matter `demo:` keeps story 90. The doc stays
  `draft`; F5 closes it.
- **VX doc:** the Test cells of VX-30 and VX-32 (point to the EM rows).
- **task.md:** the F1a row's content (Q1's parts; EM-17 moved).
- **traceability-matrix.md:** the EM rows built in F1a.

## 10. Exit criteria

1. Every criterion of section 3.1 has a test that passes, and its Test cell
   names the file.
2. `mise run verify` passes with all gates, no `--skip`, at the end of each
   part.
3. Story 90 runs in `mise run demo`, and every older story passes with the
   new names.
4. `rg -n 'services::DIRECTORY|roym:directory|roym_directory|"directory\.'`
   over `crates apps xtask mise.toml` (excluding `.claude`) finds nothing
   (T40 checks the same).
5. Component and Hub sizes are recorded in status.md and inside the stop
   values of section 7.4.
6. The Deviations of section 2.3 are written; the change docs stay `draft`.
7. The backlog rows of section 8 are added, changed or moved.
8. status.md has the F1a row up to date for each PR, with tool names and
   evidence appended.

## 11. What F1a does not do

- No authority on another node: no remote feed reads, no reader list
  (`membership.changes` admits only `Caller::Internal`), no stale rule
  (EM-14), no publish-time `call-all` (F1b).
- No wants at the exchange; the three want refusals of the M08D code stay
  (F2).
- No `in_return`, `include_unpriced`, `include_remote`, and no relevance
  score; `relevance` still sorts as `newest` (F3).
- No `inbox` methods beyond `ping`, no mailbox, no matching (F4).
- No friends, no `hops`, `budget_ms` or `visited` handling; F1a's
  `exchange.search` ignores those fields (F5).
- No change to the dispatch time rule (D-F1a-3).
- No several admins for one SynOrg (EM doc question 18).
- No migration of an existing `directory` store or bundle (pre-release rule).
