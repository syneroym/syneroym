---
status: done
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
  - crates/substrate/tests/e2e/demo/90-roym-exchange.spec.ts
  - crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts
  - crates/substrate/tests/e2e/demo/92-roym-cross-synorg.spec.ts
  - crates/substrate/tests/e2e/demo/93-roym-find-filters.spec.ts
  - crates/substrate/tests/e2e/demo/94-roym-match-notify.spec.ts
  - crates/substrate/tests/e2e/demo/95-roym-friend-exchange.spec.ts
  - crates/substrate/tests/e2e/demo/96-roym-evidence.spec.ts
---
# Roym exchange and membership

*Reader: developers who plan and build M08F (discovery and matching), and the project owner, who answers the questions under [Open questions](#open-questions).*

This is the **exchange and membership module** change document of the [Roym Value Exchange](../roym-value-exchange/change.md) (the overview). It covers three modules of the overview's architecture table: **Membership**, **Exchange** and the **Search client**. It also covers the parts of Want-Bid that are not matching: publishing a want, answering it with a bid, and comparing bids. It gives the `inbox` service its methods, checks and limits. The overview gives the rules. This document gives the services, the methods, the storage, the limits and the checks. Where it differs from the overview or from a sibling change, the difference is in [Differences from the overview and sibling changes](#differences-from-the-overview-and-sibling-changes).

**In short.** Today one Roym service, `directory`, is both a SynOrg's member list and its search index, and it also holds each person's list of directories. After this change, a SynOrg can run a **membership authority**, an **exchange**, or both. An exchange can accept members of other SynOrgs' authorities. Each person chooses which authorities they trust. People can publish wants as well as offerings, answer a want with a bid, get told about new matches, and search friend exchanges through their own exchange.

Related documents, and what each one owns:

| Document | Owns | What this document does with it |
| --- | --- | --- |
| [roym-value-exchange](../roym-value-exchange/change.md) (overview) | `VX-3` to `VX-6`, `VX-30` to `VX-36`, `VX-52` | Refines them into `EM-*` rows. Each VX row's Test cell will name the EM rows. |
| [roym-intent-matching](../roym-intent-matching/change.md) | `IM-3` to `IM-21`: hard filters, relevance, personal ranking, standing wants, match notifications | Builds the services and wire methods that those rows run on. Does not restate its rows. Asks its open questions here (questions 10 to 14), because M08F starts before that document gets another round. |
| [roym-agreements](../roym-agreements/change.md) | the quote, `answers`, `home_exchange`, `AG-3` | Fills `answers.kind = "want"` and `home_exchange`. Adds `found_at` to the enquiry. |
| [roym-intents](../roym-intents/change.md) (done) | the intent record, `IN-6` | Removes refusals 1 to 3 of `IN-6`. Adds `inbox_address` to the record. |
| [roym-shop](../roym-shop/change.md) (done) | the browse query, `SH-13` | Runs the query at the exchange and across many exchanges. Adds three query fields. |
| [roym-open-foundation](../roym-open-foundation/change.md) (done) | the federated query library (`OF-7`), the unknown-field rule (`OF-18`), the event feed | Changes the library's sources and request. Follows `OF-18`. Adds two event kinds. |
| [roym-multilingual](../roym-multilingual/change.md) (done) | the want display hook point (`ML-26`) | Builds it in F2. |
| [roym-obligations](../roym-obligations/change.md) (done) | `obligation`, the rule that a mailbox is optional (its open question 13) | `inbox` follows the same mailbox rule. |
| [service-mailbox](../service-mailbox/change.md) | mailboxes, `mailbox_methods` | `inbox.notify` is mailbox-eligible. |

## Terms

- **Participant, intent, offering, want, bid, enquiry, quote author, friend exchange, home exchange, wire-reachable method:** see the [overview](../roym-value-exchange/change.md#terms).
- **Membership authority** (short: **authority**): a SynOrg role. It vouches for its members: it issues membership credentials, revocations and suspensions. Example: a plumbers' guild that signs "Asha is our member, for plumbing, in Pune, until June 2027". It is built as the `membership` service. One owner runs it, as every SynOrg today (requirements, "Ecosystem Contracts and Governance"). Its members have no admin rights ([question 18](#open-questions)).
- **Member:** a person who holds an authority's credential. A member is not an authority.
- **Exchange:** a SynOrg role. It holds published offerings and wants, answers searches, matches wants with offerings, and forwards to friend exchanges. It is built as the `exchange` service. It holds no balances, no money and no deal data. One owner runs it. It may accept the members of several authorities, and none of them governs it.
- **Membership status:** an authority's signed records about one member: credentials, revocations and suspension decisions. In code it is `MembershipEvidence` ([`membership.rs:93`](../../../../crates/roym_core/src/membership.rs#L93)). It is not reputation. It says only whether the membership is valid now, expired, out of scope, revoked or suspended. Reputation (evidence and opinions) is M08G. The word "standing" was used before ([question 19](#open-questions)).
- **Publishing policy:** an exchange's rule for who may publish to it.
- **Status cache:** the exchange's copy of each member's membership status from each authority in its policy, with the time it was read.
- **Changes feed:** the method `membership.changes`. It lists the members whose status changed after a given time.
- **Search client:** the part of Roym that searches for one person on their own node: their list of exchanges, their list of trusted authorities, and their searches. In this design it is the **client half** of the `exchange` service ([question 1](#open-questions)).
- **Local source, remote source:** the two kinds of source in one search. The local source reads data on the searching node itself. A remote source is another exchange. See [One search path](#one-search-path-for-the-client-and-the-exchange).
- **Trusted authorities:** a person's own list of authorities whose credentials they count as positive.
- **Routing id:** the address that another node uses to call one service of a person's Roym app ([roym-intents](../roym-intents/change.md#terms)). An offering already carries `conversation_address` and `shop_address`.
- **Drive:** a local call that the node's wake worker makes on a timer or on an event ([ADR-0031](../../../decisions/0031-node-local-wake.md)), as for `transaction.drive` and `obligation.drive` today.
- **Standing want, match notification, `inbox`:** see [roym-intent-matching](../roym-intent-matching/change.md).
- SynOrg, SynApp, DID: see [TERMINOLOGY.md](../../../TERMINOLOGY.md).

## Problem

Today one `directory` service does three jobs ([`app.rs:3`](../../../../crates/roym_directory/src/app.rs#L3)):

1. **Member list (trust half).** Members, credentials, revocations, suspensions, and `directory.standing`.
2. **Search index (server half).** Publications, search and browse.
3. **Client half.** The person's list of directories, one search across them, publishing to them, and calls to other people's shops.

This blocks M08F in five ways:

- **One role needs the other.** The index admits and lists only members whose credential was issued by this installation's own owner ([`publication_ops.rs:33`](../../../../crates/roym_directory/src/app/publication_ops.rs#L33), [`standing.rs:276`](../../../../crates/roym_directory/src/app/standing.rs#L276), [`search_ops.rs:550`](../../../../crates/roym_directory/src/app/search_ops.rs#L550)). Guild G cannot let members of cooperative C publish, and a SynOrg cannot run an index without a member list (`VX-30`, `VX-31`).
- **The client trusts one issuer per directory.** It pins the directory's issuer on first contact ([`client_sources.rs:36`](../../../../crates/roym_directory/src/app/client_sources.rs#L36)). A result from an exchange that accepts several authorities cannot be judged with one pin (`VX-32`).
- **Wants cannot leave the node.** Every path refuses a want with `want-not-published` ([`publication_ops.rs:341`](../../../../crates/roym_directory/src/app/publication_ops.rs#L341)), and a quote that answers a want is refused with `answers-kind-not-supported` ([`transaction.rs:331`](../../../../crates/roym_core/src/transaction.rs#L331)). Nobody can publish a need or bid on one (`VX-3`).
- **Directories do not know about each other** (`VX-33` to `VX-36`), and **nothing tells a person about a new match** (`IM-10`, `IM-14`).
- **Two query formats.** `directory.search` takes `SearchQuery` ([`directory.rs:169`](../../../../crates/roym_core/src/directory.rs#L169)) and `directory.browse` takes `BrowseQuery` ([`browse.rs:78`](../../../../crates/roym_core/src/browse.rs#L78)). The federated query library runs only the first (backlog row "The federated query library runs only `directory.search`").

The overview and the matching change give the rules. They leave the services, the methods, the policy format, how membership status travels between SynOrgs, and the wire lists to this document (overview, "Notes for the module documents"; [M08F task.md](../../milestones/M08F-discovery-and-matching/task.md)).

## What a participant can do after this change

- A SynOrg operator runs a membership authority, an exchange, or both, on one installation.
- An exchange operator chooses who may publish: anyone, or members of one or more authorities, also authorities of other SynOrgs.
- A participant publishes offerings and wants to the exchanges they choose.
- A participant searches all their exchanges with one filter panel. Results from their exchanges' friend exchanges come in the same answer, each labelled with the exchange it came from.
- A participant chooses which authorities they trust. A credential from any other authority shows as "unknown authority". A result with no credential shows "no credential". Neither looks positive.
- A participant answers a want with a bid. The wanter sees every bid side by side, asks a bidder for a revised bid, accepts one or more, and closes the want in one action.
- A participant is told when a new offering matches their want. When they ask for it, they are also told when a new want matches one of their offerings. This works when their node was offline, if they have a mailbox.

## Scope and non-goals

- In scope:
  - Split `directory` into `membership` and `exchange`, and remove `directory`.
  - The `membership` service: its methods, its wire methods and the changes feed.
  - The `exchange` service: settings, the publishing policy, the status cache, publishing offerings and wants, one search method, the exchange's own moderation of intents, friend exchanges, forwarded searches and wants, matching jobs, and sending match notifications.
  - The client half: the list of exchanges, the trusted authorities, one search across exchanges with the browse query, publishing to exchanges, status checks, and the shop calls (moved unchanged).
  - The `inbox` service.
  - A ranked text read in the data-layer interface (`data_db` and the WIT), so that the exchange can sort by relevance ([Relevance](#one-query-exchangesearch)).
  - Bids: answering a want, the bid list, closing a want, and the `home_exchange` field.
  - The wire-reachable method list of each new service.
  - The Hub screens and `roymctl` commands for all of the above.
- Not in scope:
  - Showcase and fuel, unless the owner decides otherwise ([question 15](#open-questions)).
  - Evidence and opinions at the exchange, and forwarded reads of them (`VX-37` to `VX-44`, `VX-51`). M08G.
  - Exchange aggregates (`VX-47`). Later.
  - Forwarding more than one hop. `MAX_HOPS` is 1 in M08F ([question 17](#open-questions)). The hop count, `visited` and the time budget are built, so a later change raises one constant.
  - Sharding one exchange's index (Milestone 7).
  - A reservation owned by the receiver of a commitment (`reserved_by`, agreements change). In a bid the bidder gives the service and writes the quote, so the giver reserves, as in List-Search today.
  - First contact in Conversation with an offline wanter. It is a separate Conversation change, with a published prekey bundle ([question 7](#open-questions)).
  - Several admins for one SynOrg ([question 18](#open-questions)).
  - Want-reach policies other than the default ([question 9](#open-questions)).
  - Embedding search and a translation engine. Only the hook points (`IM-19`, `IM-20`).
  - Paying for search, for a showcase or for notifications.

## Acceptance criteria

The "Refines" column names the row of another document that this row helps meet. That document owns the named row. This document owns every `EM-*` row.

| ID | Criterion | Refines | Test |
| --- | --- | --- | --- |
| **Services** | | | |
| EM-1 | The `directory` service is gone. Three services take its place on every Roym node: `membership`, `exchange` and `inbox`. The manifest, `services::ALL`, the route table, the native bindings and the WASM build all list them. A method with the old prefix `directory.` answers `-32601` locally. | VX-30 | Parity: `crates/roym_web/tests/dual_build_parity/exchange.rs` (`old_directory_method_names_answer_method_not_found_locally_parity`); contract: `crates/roym_web/tests/method_contract/contract.rs`; guard: `crates/roym_web/tests/method_contract/old_service_word.rs`. |
| EM-2 | A node with authority settings and no exchange settings answers `membership.info` and refuses `exchange.publish` with `no-exchange`. A node with exchange settings and no authority settings does the reverse: `membership.info` answers `null`, and `credential.issue` is refused with `no-authority`. | VX-30 | Parity: `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`exchange_settings_only_info_answers_null_and_credential_issue_answers_no_authority_parity`). |
| EM-3 | `membership` and `inbox` make no outbound call. Three checks prove it. (1) A source scan of the non-test code under each Roym crate's `src/` fails when `CallTarget::Service`, or a bare `Service(` in a file that imports `CallTarget`, appears outside `roym_exchange`, `roym_obligation` and `roym_federated_query`. The scan leaves out the generated `bindings.rs`, `roym_core::testing` and `tests` modules. (2) A `cargo metadata` check fails when any crate other than `syneroym-roym-exchange` depends on `syneroym-roym-federated-query`. (3) In the `membership` and `inbox` unit tests, the `roym_core` test proxy asserts that it saw no outbound call. | | Unit: `crates/roym_membership/src/app/changes/tests.rs`, `status/tests.rs` and `crates/roym_inbox/src/app.rs` (`assert_no_outbound`); xtask: `xtask/src/outbound_calls.rs` (unit tests and `cargo xtask check-outbound-calls`), `xtask/src/verify.rs` gate. |
| EM-4 | Each service's wire table is exactly the list in [Wire-reachable methods](#wire-reachable-methods). Every other method answers `-32013` over the wire. A wire method ignores unknown input fields; a local method refuses them with `-32602`. | OF-18 | Parity: `crates/roym_web/tests/method_contract/contract.rs`, `contract_exchange.rs`, `contract_membership.rs` (`every_exchange_method_has_typed_input_and_output`, `every_membership_method_has_typed_input_and_output`, `every_method_answers_off_the_node_as_its_wire_rule_says`); `crates/roym_web/tests/dual_build_parity/membership.rs`. |
| **Membership authority** | | | |
| EM-5 | `membership.status` answers what `directory.standing` answers today, with the same evidence selection and caps. | VX-31 | Parity: `crates/roym_web/tests/dual_build_parity/trust.rs` (scenario 175), `trust_evidence_cap.rs`; Unit: `crates/roym_membership/src/app/status/tests.rs`. |
| EM-6 | `membership.changes` returns the members whose status changed at or after `since_secs`, each with its current signed evidence, ordered by `(updated_at_secs, member_did)`. A page holds at most 100 members and 512 KiB of JSON, and names the next position. A member whose membership status became empty is returned with empty evidence. A `since_secs` older than the kept window answers `reload: true`. | VX-31 | Unit: `crates/roym_membership/src/app/changes/tests.rs` (`change_read_orders_by_time_then_member_and_continues_inside_one_second`, `full_read_walks_member_order_and_returns_empty_rows`, `reload_is_true_for_an_old_cursor_and_empty_old_rows_are_pruned`, `a_large_page_is_cut_before_512_kib`, `case_one_hundred_members_is_one_page`); Parity: `crates/roym_web/tests/dual_build_parity/membership.rs`. |
| EM-7 | `membership.changes` answers only the exchanges on the authority's reader list ([question 3](#open-questions)), and a same-node call. Any other caller gets `-32013`. | | Parity: `crates/roym_web/tests/dual_build_parity/membership.rs` (`membership_changes_reads_only_from_a_local_caller_parity`: a wire caller gets `-32013`; after `add-reader` the same call answers a page; after `remove-reader` it gets `-32013` again); Unit: `crates/roym_membership/src/app/readers/tests.rs` (`add_relist_and_remove_readers`, `require_reader_admits_internal_and_listed_verified_callers`, `require_reader_refuses_anonymous_and_failed_reads`, `refused_caller_learns_nothing_from_malformed_params`); Substrate: `crates/substrate/tests/roym_membership_remote_e2e.rs` (`a_member_of_an_authority_on_another_node_publishes_and_is_removed_on_revocation`: `not-a-reader` until the authority lists the exchange). |
| EM-8 | After each status change, `membership` records one `membership.status` event on the node's event bus, after the write commits. | | Unit: `crates/roym_membership/src/app/status/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/events.rs` (`issuing_a_membership_credential_records_a_membership_status_event_in_both_builds`, `membership_import_records_one_event_with_no_subject_in_both_builds`). |
| **Exchange: policy and membership status** | | | |
| EM-9 | An exchange's settings hold a publishing policy: mode `open`, or mode `members` with 1 to 8 authorities, each with a routing id and a pinned issuer DID. In `members` mode, `exchange.publish` admits an intent only when at least one listed authority's cached membership status for its owner is valid, and covers its categories and, for an offering, its service areas. The same rule covers offerings and wants. A withdrawn version is always admitted. A refusal is `not-admitted`, with each authority's verdict in `data`. | VX-30, VX-31 | F1a part (own authority): Parity: `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`mode_members_admits_a_valid_member_and_refuses_a_non_member_parity`, `policy_switch_open_to_members_hides_at_once_and_back_after_one_drive_parity`); Unit: `crates/roym_exchange/src/app/status_cache/tests.rs` (`listed_window_for_unions_authority_windows_and_missing_row_is_zero`). F1b, authorities on other nodes: Parity: `exchange_status_publish.rs` (`a_member_of_the_remote_authority_publishes_with_no_drive_and_a_stranger_is_refused_parity`) and `exchange_status_remote.rs` (`a_drive_reads_a_remote_feed_and_lists_the_members_offerings_parity`, `open_mode_lists_a_non_member_and_a_member_gets_the_remote_pair_parity`, and the four `set_settings_*_parity` tests); Unit: `crates/roym_exchange/src/app/admission/tests.rs`. |
| EM-10 | In `open` mode, any verified caller may publish any intent that verifies, within the publication limits. Results still carry membership status from the listed authorities when the exchange holds it. `policy` has no default: `exchange.set-settings` refuses settings without it with `-32602`. | | Parity: `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`mode_open_admits_a_verified_non_member_and_shows_no_pair_parity`, `set_settings_without_policy_is_refused_parity`). |
| EM-11 | When a listed authority runs on another node, a revocation or a membership suspension there removes the member's intents from `exchange.search` within `status_cache_secs` plus 60 s, when at most 500 members changed at that authority since the exchange's last read. A full read of that authority does not stop the change reads. `exchange.info` states `status_cache_secs`. | VX-31 | Parity: `exchange_status_remote.rs` (`a_revocation_at_a_remote_authority_removes_the_offering_and_a_regrant_restores_it_parity`, `five_hundred_revoked_members_leave_within_a_few_short_drives_parity`) and `exchange_status_remote_load.rs` (`eight_authorities_with_many_members_settle_and_then_make_no_call_parity`), all under `crates/roym_web/tests/dual_build_parity/`; Substrate: `crates/substrate/tests/roym_membership_remote_e2e.rs` (`a_member_of_an_authority_on_another_node_publishes_and_is_removed_on_revocation`: two real nodes, `status_cache_secs` 60, gone within 150 s). |
| EM-12 | When the authority runs on the same node, the same removal happens within 5 s, through the same feed call, woken by the `membership.status` event. | VX-31 | Parity: `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`revocation_and_regrant_show_after_drive_parity`); Substrate: `crates/substrate/tests/roym_trust_e2e.rs` (`revocation_removes_the_offering_from_search_within_five_seconds`). |
| EM-13 | `exchange.publish` reads a missing or stale status row from every listed authority in one batched call before it decides. `exchange.search` never calls an authority. | | Parity: `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`mode_members_admits_a_valid_member_and_refuses_a_non_member_parity`, `one_hundred_refused_publishes_write_no_cache_row_and_count_against_the_limit_parity`). F1a covers the own authority; F1b adds remote authorities: Unit: `crates/roym_exchange/src/app/admission/tests.rs` and `status_cache/tests/publish_read.rs`; Parity: `exchange_status_publish.rs`; Substrate: `roym_membership_remote_e2e.rs` (`publishing_while_a_listed_authority_is_down_stays_fast_and_leaves_the_feed_read_working` and `a_publish_waiting_on_two_stopped_authorities_ends_under_the_guest_limit`; T31's burst is sent by the exchange's own owner through the local gateway and proves the live authority is read while the burst runs, while T12 proves the verified-caller plain-call shapes). The publish-time read uses plain calls, not one batched call (see Deviations). |
| EM-14 | ~~A status row that could not be read again for longer than 24 hours (`STATUS_STALE_SECS`, [question 4](#open-questions)) stops listing the member's intents~~ (replaced by D-EM-9: the rule is per authority, not per row). An authority that has given no good answer for `max(24 hours, 2 × status_cache_secs)` stops listing its members' intents, and `exchange.info` names the authority and the time it was last read. | | Unit: `crates/roym_exchange/src/app/status_cache/tests/stale.rs`; Parity: `exchange_status_remote.rs` (`a_stale_authority_lists_nothing_and_the_others_stay_until_it_answers_again_parity`, `a_refused_feed_from_the_start_goes_stale_a_day_after_the_first_try_parity`) and `exchange_status_publish.rs` (`exchange_info_shows_each_authority_without_its_error_and_the_owner_sees_the_full_state_parity`). |
| EM-15 | The exchange hides one intent with a signed `moderation-decision` of scope `intent`, signed by the exchange's owner, and lifts it the same way. An authority signs decisions of scope `membership` only. The exchange's hide also covers what its friends send. | | Parity: `crates/roym_web/tests/dual_build_parity/exchange_status.rs` (`hide_removes_republish_is_refused_withdraw_is_taken_and_unhide_restores_parity`); Unit: `crates/roym_exchange/src/app/hide_ops/tests.rs` (`hide_cut_permanent_timed_lifted_and_expired`). Friends: `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`what_this_exchange_hides_is_left_out_of_a_friends_results_until_the_hide_is_lifted`), `crates/roym_exchange/src/app/friends/tests/matches.rs` (`an_offering_hidden_here_is_refused_and_dropped_while_it_waits`, `a_hidden_want_drops_the_waiting_match`). |
| **Search client: trust** | | | |
| EM-16 | The client keeps a list of trusted authorities (routing id, issuer DID, label), apart from its list of exchanges. A result's membership status from a trusted authority shows the authority's verdict. Membership status from an authority not on the list shows `unknown-authority`. A result with no membership status shows `no-credential`. Neither is ever shown as positive. A source has no pinned issuer any more. | VX-32 | Unit: `crates/roym_federated_query/src/tests/trust.rs`; Parity: `dual_build_parity/trust_sources.rs`, `dual_build_parity/trust.rs`; Substrate: `roym_trust_e2e.rs`; Hub: `roym-trust.spec.ts` |
| EM-17 | `exchange.check-status` calls the trusted authority's `membership.status` directly, so a revocation shows at the next check, whatever any exchange holds in its cache. | VX-31 | Parity: `dual_build_parity/trust.rs`, `dual_build_parity/trust_sources.rs`; Substrate: `roym_trust_e2e.rs`; Hub: `roym-trust.spec.ts` |
| **Query** | | | |
| EM-18 | `exchange.search` takes the shared browse query. It is the one search method ([question 2](#open-questions)). It answers one page with facets and a cursor, at most 768 KiB. With `kind: want` it answers wants. | SH-13 | Parity: `dual_build_parity/browse.rs`, `dual_build_parity/exchange.rs`; Unit: `crates/roym_federated_query/src/tests/find.rs` |
| EM-19 | `exchange.find` runs one browse query across up to 8 exchanges through the federated query library, and returns one merged page. Every result names its source exchange, and the node verifies every result it shows. It verifies at most 70 result envelopes for one `find`, whatever the hop count: the at most 50 that enter the merged page, and at most 20 refused ones. A test runs the worst case (8 exchanges, each answer full, with full friend parts and full evidence) on the WASM build under the default instruction limit. A read of deal evidence (`exchange.read-evidence`) is a different call with its own limit of 560 signed records ([reputation](../roym-reputation/change.md#evidence-at-the-home-exchange-g1b)). The client and the exchange use the same search code ([One search path](#one-search-path-for-the-client-and-the-exchange)). | SH-13, OF-7 | Unit: `crates/roym_federated_query/src/tests/verify.rs`, `trust.rs`; Parity: `dual_build_parity/exchange_find.rs` (ceiling and hostile pairs). Friends: Unit: `crates/roym_federated_query/src/tests/friends.rs` (`envelope_checks_stop_at_seventy`, `bad_friend_copies_never_take_the_checks_of_own_results`). |
| EM-20 | The browse query gains three optional fields: `include_unpriced` and `include_remote` (both false by default) and `in_return` (absent by default). F3 plan Q2 adds `categories` (1 to 8 codes, any one matches, refused with `category`). An exchange or a shop that does not know a field ignores it. | IM-3 | Unit: `crates/roym_core/src/browse/tests/check.rs`, `browse/tests/columns.rs`, `browse/tests/eval.rs`, `browse/tests/in_return.rs`, `browse/tests/facets.rs`, `browse/tests/reads.rs`, `browse/tests/relevance.rs`, `browse/tests/page.rs`, `matching/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/exchange_filters.rs` (`scenario_333_filter_fields_match_the_evaluator_over_real_sqlite_parity`, `scenario_336_all_new_fields_with_relevance_agree_on_both_builds`, `scenario_336_ranked_search_returns_the_best_two_hundred_parity`), `exchange_filters::scenario_337_find_for_want_refusals_and_fitting_result_parity` and `roym_federated_query/src/tests/verify.rs` (`a_failing_query_copy_is_refused_and_the_next_good_copy_kept_with_area_and_distance`); Substrate: `crates/substrate/tests/roym_find_filters_e2e.rs`; Hub: `crates/roym_web/ui/src/shop/filter_panel.test.ts`, `shop/in_return_section.test.ts`, `exchanges/personal_rank.test.ts`, `exchanges/sort_menu.test.ts`, `exchanges/query_builder.test.ts`, `wants/find_offerings.test.ts`, `wants/wants.test.ts`; Story: `93-roym-find-filters.spec.ts`. |
| **Wants and bids** | | | |
| EM-21 | An exchange takes a want. Refusals 1 to 3 of `IN-6` are removed, and so are the three want refusals added in M08D: the federated query library refuses a want hit only when the query asked for offerings, `exchange.import` takes a want, and `exchange.search` answers wants for `kind: want`. A want leaves `exchange.search` at its close time, or when a withdrawn version is published. | VX-3, IM-13 | Unit: `crates/roym_core/src/intent/tests/want.rs`, `crates/roym_core/src/browse/tests/eval.rs` (`the_kind_filter_is_symmetric_and_a_want_closes_on_time`, `a_wants_budget_answers_the_price_filter`), `crates/roym_federated_query/src/tests/verify.rs` (`a_want_hit_is_checked_against_the_query_kind`), `crates/roym_exchange/src/app/search_ops/tests.rs` (`a_wants_index_row_holds_its_area_kind_budget_and_close_time`, `the_kind_filter_keeps_one_kind_from_filling_the_read_limit`), `crates/roym_exchange/src/app/publication_ops/tests/marks.rs` (`withdrawn_versions_of_unknown_intents_write_no_marks`). Contract: `crates/roym_web/tests/method_contract/contract_intents.rs` (`exchange_import_takes_a_bundle_with_a_want_and_it_is_searchable`), `contract_browse_exchange_queries.rs` (`exchange_browse_with_kind_want_answers_a_saved_want`). Parity: `dual_build_parity/exchange_publish.rs` (`a_want_is_found_by_kind_and_leaves_at_its_close_time_parity`, `a_withdrawal_mark_stops_a_replay_and_expires_parity`). Substrate: `roym_want_e2e.rs`. Hub: `crates/roym_web/ui/src/wants/wants.test.ts`, `crates/roym_web/ui/src/screens/exchanges.ts`. |
| EM-22 | An exchange refuses a want whose area is not approximate (the `IN-5` rule), with the same code the owner's node gives. | VX-4 | Unit: `crates/roym_core/src/intent/tests/want.rs` (`a_box_is_refused`, `a_verify_failure_carries_the_record_code`). Parity: `dual_build_parity/exchange_publish.rs` (`a_want_with_a_box_area_is_refused_with_want_area_parity`). Hub: `crates/roym_web/ui/src/wants/wants.test.ts` (the editor refuses a circle under 1 km and warns about street addresses). |
| EM-23 | A bid is a quote whose `answers` is `{ kind: "want", intent_id, record_id }`. The wanter's node takes it only when the want is its own, active, and not past its close time. Otherwise the node declines it on its own with a `deal-decline` record of code `want-closed` or `want-unknown`, with no person action. Both codes join `DECLINE_CODES`. | VX-3 | Unit: `crates/roym_transaction/src/app/tests/want_quote.rs` (`a_bid_signs_want_answers_and_input_home_exchange`, `a_bid_refuses_each_want_shape_with_its_code`), `tests/want_intake.rs` (`an_active_want_takes_a_bid_and_an_older_version_takes_it_with_a_notice`, `unknown_withdrawn_and_past_close_wants_are_declined_with_their_codes`, `a_declined_bid_is_held_and_its_decline_card_carries_the_code`), `crates/roym_core/src/transaction/decline.rs`. Parity: `dual_build_parity/want_bid.rs` (`scenario_want_bid_accept_and_withdraw_declines_a_second_bid_parity`). Substrate: `roym_want_bid_e2e.rs`. |
| EM-24 | `transaction.bids` lists every bid on one want, one row for the latest version of each deal (quote id): its state (`open`, `accepting`, `accepted`, `declined`, `expired` or `not-formed`), what each side gives, the totals for each side and the difference, its notices and whether more rows exist (`truncated`). The Hub shows them side by side. | VX-3, VX-56 | Parity: `dual_build_parity/want_bid.rs` (`scenario_want_bids_totals_and_kind_not_in_gives_parity`, `scenario_revised_want_bid_replaces_the_old_row_parity`, `scenario_bid_home_exchange_notice_uses_the_published_address_parity`). Unit: `crates/roym_transaction/src/app/tests/want_bids.rs` (`bids_sorts_open_rows_before_the_cap_and_sets_truncated`, `bid_states_accepting_and_not_formed_and_close_leaves_them_alone`, `a_101st_open_bid_on_one_want_is_refused_with_no_quote`), `tests/want_intake.rs` (`a_closed_want_does_not_flag_its_bids_with_stale_notices`). Hub: `crates/roym_web/ui/src/wants/wants.test.ts`, `crates/roym_web/ui/src/deals/deal_totals.test.ts`, `crates/roym_web/ui/src/cards/templates/quote.ts`. Substrate: `roym_want_bid_e2e.rs` (`three_nodes_show_two_bids_in_the_wanters_bid_list`). |
| EM-25 | The wanter asks a bidder for a revised bid with "Suggest changes", as for any quote. The bidder's new version replaces the old one in the list. | VX-3 | Unit: `crates/roym_transaction/src/app/tests/want_quote.rs` (`a_revision_keeps_one_request_on_sender_and_receiver`, `the_sender_refuses_a_revision_answering_another_want_or_kind`). Parity: `dual_build_parity/want_bid.rs` (`scenario_revised_want_bid_replaces_the_old_row_parity`). Substrate: `roym_want_bid_e2e.rs` (`want_publish_find_bid_revise_and_accept_parity`). Hub: `crates/roym_web/ui/src/wants/wants.test.ts` (Suggest changes and Open chat). |
| EM-26 | The wanter accepts one bid or more, each as its own agreement, and declines others one by one. Close is one local action, `transaction.close-want`: it saves the withdrawn version, declines every open bid with `want-closed`, and the `exchange` drive sends the withdrawn version to every exchange in `published_to` until each one takes it ([question 6](#open-questions)). `close-want` signs at most 10 declines inline and leaves the rest as queued rows (`pending_declines`). A test closes a want while one of its exchanges is offline: the want leaves that exchange after it comes back. | VX-3 | Unit: `crates/roym_transaction/src/app/tests/want_bids.rs` (`close_want_declines_ten_inline_and_leaves_the_rest_pending`, `decline_waiting_drops_a_refused_quote_and_stops_retrying_a_transport_error`, `bid_states_accepting_and_not_formed_and_close_leaves_them_alone`), `tests/want_intake.rs` (`close_want_refuses_an_offering_or_unknown_intent`), `crates/roym_exchange/src/app/drive/tests/withdrawals.rs` (including `status_none_reenqueues_same_key_as_one_try_and_one_send`, `a_stopped_row_is_skipped_and_a_closed_stopped_row_becomes_done`, `own_exchange_success_marks_the_row_and_errors_stop_at_five_without_withdrawing`, `sixteen_hundred_active_rows_examine_one_hundred_and_let_the_feed_run`, `every_row_is_examined_within_sixteen_drives_and_a_slow_intent_get_stops_at_one_second`, `a_failed_withdrawal_step_does_not_stop_the_feed_read`, `at_most_two_sends_start_per_drive`). Parity: `dual_build_parity/want_bid.rs` (`scenario_close_want_leaves_an_accepted_bid_and_is_idempotent_parity`, `scenario_close_want_refuses_an_offering_and_unknown_intent_parity`), `dual_build_parity/bundles.rs` (`published_to_and_withdrawal_marks_are_backed_up_and_bounded_parity`). Substrate: `roym_want_bid_e2e.rs` (`closing_a_want_withdrawn_on_the_nodes_own_exchange_in_process`, `a_want_published_to_two_remote_exchanges_leaves_both_even_after_one_restarts`). |
| EM-27 | A two-node test with one exchange: a want is published, found, bid on, revised and accepted. The agreement receipt and the progress snapshot have the same fields and states as in List-Search. | VX-6, AG-3 | Parity: `dual_build_parity/want_bid.rs` (`scenario_want_bid_accept_and_withdraw_declines_a_second_bid_parity`), `crates/roym_core/src/deal/tests.rs` (`quote_for_an_enquiry_and_for_a_want_give_equal_receipts`, `home_exchange_must_be_a_did_key`). Substrate: `roym_want_bid_e2e.rs` (`want_publish_find_bid_revise_and_accept_parity`). |
| **Home exchange** | | | |
| EM-28 | A bid names the want's source exchange in `home_exchange`. A quote that answers an enquiry names the enquiry's `found_at` exchange in `home_exchange`, but only when the quote author's node published that offering there. Otherwise the field is absent. | VX-52 (the record part) | Unit: `crates/roym_transaction/src/app/tests/home_exchange.rs` (`an_enquiry_found_at_in_published_to_sets_home_exchange`, `an_input_home_exchange_for_an_enquiry_is_refused`, `a_published_to_error_gives_no_home_exchange_and_a_warning`, `as_listed_auto_accept_needs_the_found_at_exchange_when_there_is_one`), `tests/as_listed_terms.rs` (`home_exchange_passes_only_when_it_is_the_enquirys_found_at`), `tests/want_quote.rs` (`a_bid_signs_want_answers_and_input_home_exchange`, `a_bid_refuses_each_want_shape_with_its_code`). Parity: `dual_build_parity/want_bid.rs` (`scenario_bid_home_exchange_notice_uses_the_published_address_parity`). Hub: `crates/roym_web/ui/src/wants/wants.test.ts` (bid modal sends `want` and `home_exchange`; quote card wording). |
| **Matching and the `inbox`** | | | |
| EM-29 | The exchange matches from a job queue on its drive, never inside a caller's request. One offering version is matched against at most 500 standing wants, and one want version against at most 500 offerings. Each version causes at most 50 notifications. `exchange.info` counts what was cut, oversized, evicted from the memory-row cap, dropped stale, daily limited and dropped jobs (F4 plan P4, P6, P16, P23, P25). | IM-9 to IM-11 | Unit: `crates/roym_exchange/src/app/matching_jobs/tests.rs` (`offering_job_cuts_at_five_hundred_wants_and_fifty_notifications`, `match_job_cap_drops_the_oldest_and_old_jobs_expire`, `an_oversized_notification_is_never_queued_or_sent`), `drive/tests.rs` (feed reserve and starvation), `drive/notify_queue/tests.rs` (`two_receivers_do_not_block_each_other_and_daily_limited_counts_per_row`, `run_reports_more_only_for_due_queued_rows`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_matching.rs` (scenario 341); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`; Hub: `crates/roym_web/ui/src/wants/publish.test.ts`. |
| EM-30 | `inbox` is deployed `public`. Its mailbox is optional, as for `obligation`. `inbox.notify` takes a call only from an exchange that the person searches or published to. `exchange` pushes that list to it. A call from an exchange on the same node arrives as `Caller::Internal` and is admitted, with the daily slot key `internal`. Its checks, in order, are: owner issuer (`not-yours`, F4 plan P2), shared size cap, idempotency key, expiry (`expired`, P3), mutes, the matched intent's signature, then the daily limit per exchange just before the write (P9, P22). It stores the notification and records one `inbox.match` event. It holds no keys. | IM-14 to IM-18 | Unit: `crates/roym_inbox/src/app/notify/tests.rs` (`an_allowed_caller_is_stored_and_an_unlisted_caller_is_refused`, `a_wrong_owner_issuer_is_refused_before_any_slot_or_write`, `a_repeat_answers_ok_and_stores_nothing_new`, `bad_inputs_get_their_order_refusals`, `the_day_limit_holds_across_a_counter_prune_and_per_caller`, `an_inbox_match_event_is_recorded_per_stored_row`, `pruning_drops_old_expired_and_excess_rows_oldest_first`), `app/list/tests.rs` (`list_is_newest_first_reports_unseen_and_marks_seen`, `large_rows_stop_at_the_byte_cap_and_page_with_next_after`), `app/mutes/tests.rs`, `app/allowed/tests.rs` (`set_allowed_replaces_the_list_sorted_and_deduped`, `set_allowed_refuses_more_than_the_cap`), `app/tests.rs` (`ping_answers_and_makes_no_outbound_call`, `address_answers_the_service_id_and_local_only_methods_refuse_a_person`); Parity: `crates/roym_web/tests/dual_build_parity/inbox.rs` (scenarios 338, 339); Contract: `crates/roym_web/tests/method_contract/contract.rs`; Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs`; Hub: `crates/roym_web/ui/src/matches/screen.test.ts`. |
| EM-31 | An intent may carry `inbox_address`, the routing id of its owner's `inbox`, under the owner's signature. A want has it by default unless the owner unticks the box, and gets match notifications. An offering gets them only when its owner opts in by carrying it ([question 10](#open-questions)). The notification carries the intent's issuer from the exchange's verified index row; the inbox accepts only when it equals its own owner DID (F4 plan P2). | IM-11, IM-17 | Unit: `crates/roym_core/src/intent/tests.rs` (`inbox_address_round_trips_in_a_signed_intent`, `inbox_address_refuses_too_long_and_non_did_values`, `an_old_envelope_without_inbox_address_verifies`), `crates/roym_catalog/src/app/intent_ops/tests/inbox_notify.rs` (`a_new_want_gets_inbox_address_and_an_offering_does_not`, `notify_true_and_false_win_over_the_kind_default`, `an_update_without_notify_keeps_the_prior_state`, `a_failing_inbox_sibling_gives_inbox_unavailable`, `invalid_want_refusal_comes_before_the_inbox_call`, `a_failed_prior_read_does_not_turn_notifications_back_on`), `crates/roym_exchange/src/app/search_ops/tests.rs` (index fields and indexes), `matching_jobs/tests.rs` (`offering_job_queues_only_matching_notified_wants`, `want_job_queues_only_opted_in_matching_offerings_as_offerer`); Parity: `crates/roym_web/tests/dual_build_parity/inbox.rs` (scenario 340); Hub: `crates/roym_web/ui/src/wants/wants.test.ts`, `listings/editor.test.ts`. |
| EM-32 | A person mutes notifications for one of their own intents. `inbox.notify` then refuses with `muted`, and the exchange stops sending for that intent version for 24 hours on any final refusal (F4 plan P8; owner answer Q2 (a), 2026-12-21). | IM-17 | Unit: `crates/roym_inbox/src/app/mutes/tests.rs` (`mute_is_idempotent_and_mutes_lists_sorted_intent_ids`, `unmute_removes_a_mute_and_ignores_an_unknown_id`), `notify/tests.rs` (`a_muted_intent_is_refused_until_unmuted`), `crates/roym_exchange/src/app/drive/notify_queue/tests.rs` (`same_node_refusal_records_a_stop_and_stays_stopped`, `delivered_row_blocks_a_repeat_until_its_keep_until`, `send_time_recheck_drops_stale_rows`), `matching_jobs/tests.rs` (`withdrawal_forgets_job_and_rows_on_both_sides`); Substrate: `crates/substrate/tests/roym_match_notify_e2e.rs` (mute stops a new version); Hub: `crates/roym_web/ui/src/matches/screen.test.ts`; Story: `94-roym-match-notify.spec.ts`. |
| EM-42 | One want-reach policy decides which friends receive a want and which offerers hear of it. M08F ships the default policy only: the want goes once to each friend (`IM-12`), only this exchange's offerers who opted in are notified (`IM-11`), and every match goes to the wanter. Under any policy, only an intent that carries `inbox_address` is notified, and only by an exchange its owner searches or published to. | IM-11, IM-12 | Unit: `crates/roym_exchange/src/app/reach/tests.rs` (`default_reach_notifies_the_other_side_and_forwards_wants`), `matching_jobs/tests.rs` (`offering_job_queues_only_matching_notified_wants`, `want_job_queues_only_opted_in_matching_offerings_as_offerer`, `offering_job_pairs_equal_matching_pair_for_a_fixture`), `open_to/tests.rs` (`open_to_members_passes_without_a_row_and_checks_a_cached_one`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_matching.rs` (scenario 341); Hub: `crates/roym_web/ui/src/wants/wants.test.ts`, `listings/editor.test.ts`. Friends: `crates/roym_exchange/src/app/drive/friend_sends/tests.rs` (`a_want_goes_to_every_friend_with_a_row_each_and_a_repeat_adds_none`, `a_want_without_the_notify_tick_goes_to_no_friend`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward_wants.rs` (scenario 343). |
| **Friend exchanges** | | | |
| EM-33 | An exchange lists 0 to 4 friend exchanges. For a verified caller whose request has `hops` of 1 or more, the first page of a search goes to every friend not in `visited`, in one batched call, with `hops` one lower. The answer holds the exchange's own results first, then the friends' results by the overview's merge rule. A remote source's part holds at most 10 results in total, its nested parts included. Every result names its source exchange and keeps its signature, and the client verifies it. | VX-33 | Unit: `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`friends_get_one_batch_with_a_smaller_search`, `a_full_own_page_and_four_full_parts_fit_one_answer`, `a_part_skips_a_result_that_is_too_large_and_has_no_facets`); `crates/roym_federated_query/src/tests/friends.rs`; Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`scenario_342_a_search_passed_on_to_a_friend_matches_the_native_and_wasm_builds`); E2E: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_search_reaches_a_friend_and_still_answers_when_it_is_off`); demo story 95. |
| EM-34 | A search with `hops: 0`, or with no `hops`, is answered from the exchange's own index only. An exchange never forwards with more hops than its own `max_hops` setting allows (`MAX_HOPS` is 1), and never to an exchange in `visited`. A `budget_ms` above `BASE_MS + max_hops × HOP_MS` is lowered to it. A `visited` list with more than 8 entries, or with an entry that is not a `did:key`, is refused with `-32602`. | VX-34 (changed by [question 17](#open-questions)) | Unit: `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`some_searches_ask_no_friend_and_still_name_them`, `the_time_for_friends_is_cut_from_what_the_caller_gives`); `crates/roym_core/src/method/tests/exchange.rs` (`a_search_takes_at_most_eight_visited_addresses`, `max_hops_is_zero_or_one_and_is_one_when_absent`, `a_search_input_reads_old_and_newer_callers`); `crates/roym_exchange/src/app/synorg/tests.rs` (`saving_without_max_hops_keeps_the_stored_value`). |
| EM-35 | A friend that does not answer within the time that the request's budget leaves is left out. The exchange still answers before its caller's budget ends, with its own results, and names the friend with its outcome. | VX-35 | Unit: `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`a_slow_a_refusing_and_an_absent_friend_are_named_beside_the_others`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`a_burst_of_searches_waits_for_a_slow_friend_in_at_most_two_batches`); E2E: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_search_reaches_a_friend_and_still_answers_when_it_is_off`). |
| EM-36 | `exchange.info` and every search answer list the friends' routing ids. An anonymous caller gets the exchange's own results and that list, with no forwarding. The client can search a friend directly. | VX-36 | Unit: `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`some_searches_ask_no_friend_and_still_name_them`, `a_parts_cursor_names_the_last_result_it_sent`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (scenario 342); Hub: `crates/roym_web/ui/src/exchanges/search.test.ts`, `friend_parts.test.ts`. |
| EM-37 | A friend limits forwarded searches per forwarding exchange. An exchange limits forwarding per verified caller, takes at most 10 a minute from one verified caller, and also starts at most one forwarded search in each 2 seconds across all callers. Over a limit, the answer has the exchange's own results and outcome `rate-limited` for each friend. A test sends a burst of verified searches from many keys and checks that the drive still gets a `call-all` slot. | | Unit: `crates/roym_exchange/src/app/forward_search/tests.rs` (`a_forwarded_search_is_limited_by_the_minute_and_not_by_the_hour`, `only_a_search_the_caller_passed_on_gets_the_minute_limit`, `one_forwarded_search_starts_in_each_time_step`, `the_drive_deletes_old_permits_and_keeps_the_other_node_rows`), `crates/roym_exchange/src/app/forward_search/tests/asking.rs` (`one_caller_asks_friends_at_most_ten_times_a_minute`, `a_second_search_in_one_time_step_has_its_own_results_and_no_friend`); Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`a_burst_of_searches_waits_for_a_slow_friend_in_at_most_two_batches`). |
| EM-38 | `exchange.forward-want` and `exchange.forwarded-match` answer only an exchange on the receiver's own friend list. A withdrawn want version is forwarded the same way and removes the want. Two exchanges on one node cannot forward wants to each other. | IM-12, IM-13 | Unit: `crates/roym_exchange/src/app/friends/tests.rs`, `friends/tests/matches.rs`, `drive/friend_sends/tests.rs`; Parity: `crates/roym_web/tests/dual_build_parity/exchange_forward_wants.rs` (`scenario_343_a_want_goes_to_a_friend_and_its_match_comes_back_parity`, `scenario_344_refusals_of_the_two_friend_methods_parity`), `crates/roym_web/tests/dual_build_parity/exchange_forward.rs` (`a_refused_call_of_a_friend_method_reaches_the_sender_as_a_failure`); E2E: `crates/substrate/tests/roym_friend_exchanges_e2e.rs` (`a_want_passed_to_a_friend_is_matched_and_a_closed_one_is_not`). |
| **Tools, backup and demo** | | | |
| EM-39 | `roymctl roym exchange …` and `roymctl roym membership …` replace `roymctl roym directory …`. The Hub's Directory tab becomes Exchanges, and the SynOrg screen has a Membership part and an Exchange part. No Roym method name, wire field or Hub label says "directory". A guard test checks the method names and the Hub strings. | | Hub: `crates/roym_web/ui/src/screens/synorg_members.test.ts` (suspend sends no scope and has no listing field), `crates/roym_web/ui/src/i18n/catalog.test.ts`, `crates/roym_web/ui/src/old_service_word.test.ts`; `roymctl`: `apps/roymctl/src/commands/roym/tests.rs` (membership and exchange commands); guard: `crates/roym_web/tests/method_contract/old_service_word.rs`. |
| EM-40 | `membership.export` and `.import`, and `exchange.export` and `.import`, each carry only their own collections. A backup restores both. `inbox` is not backed up. | | Parity: `crates/roym_web/tests/dual_build_parity/bundles.rs` (`membership_and_exchange_bundles_carry_their_own_sections_and_restore_parity`, `wrong_service_bundles_are_refused_before_writing_parity`); Substrate: `crates/substrate/tests/roym_restore_e2e.rs`. |
| EM-41 | Demo story 90 shows a participant publish an offering to an exchange and another participant find it. Demo story 91 shows a want, two bids, a revised bid and an acceptance. Both run in `mise run demo`. | | Story 90: `crates/substrate/tests/e2e/demo/90-roym-exchange.spec.ts` (F1a). Story 91: `crates/substrate/tests/e2e/demo/91-roym-want-bid.spec.ts` (F2), with one bidder's two offers under Q1 (a); helper `crates/substrate/tests/e2e/hub-helpers-want.ts`. |

## Design

### Facts checked in the code

Checked on `main` at `5ef4d5ad`.

1. **The wire table.** `directory` admits five methods over the wire: `directory.search`, `.browse`, `.info` and `.standing` as `Open`, and `.publish` as `VerifiedOnly` ([`api.rs:37`](../../../../crates/roym_directory/src/api.rs#L37)). The check runs at [`app.rs:225`](../../../../crates/roym_directory/src/app.rs#L225).
2. **The issuer is the owner.** Every server-side membership check uses the installation's recorded owner as the only issuer ([`app.rs:209`](../../../../crates/roym_directory/src/app.rs#L209)): publish ([`publication_ops.rs:33`](../../../../crates/roym_directory/src/app/publication_ops.rs#L33)), the search filter ([`search_ops.rs:308`](../../../../crates/roym_directory/src/app/search_ops.rs#L308), [`:550`](../../../../crates/roym_directory/src/app/search_ops.rs#L550)) and member removal ([`synorg.rs:177`](../../../../crates/roym_directory/src/app/synorg.rs#L177)).
3. **The listed window is stored in the index.** A status change rebuilds the member's status row and rewrites the time window on every index row of the member ([`standing.rs:146`](../../../../crates/roym_directory/src/app/standing.rs#L146), [`search_ops.rs:580`](../../../../crates/roym_directory/src/app/search_ops.rs#L580)). The host filter reads the window ([`search_ops.rs:382`](../../../../crates/roym_directory/src/app/search_ops.rs#L382)). So the split can keep this mechanism: only the source of the evidence changes.
4. **An empty status row is deleted** ([`standing.rs:194`](../../../../crates/roym_directory/src/app/standing.rs#L194)). A changes feed needs to report that change, so the row must stay as an empty record for a while.
5. **One issuer per check.** `CheckInput` takes one `pinned_issuer`, and `evaluate` answers `Unknown { reason: "issuer-not-pinned" }` without one ([`membership.rs:161`](../../../../crates/roym_core/src/membership.rs#L161), [`:488`](../../../../crates/roym_core/src/membership.rs#L488)). A search hit carries one `MembershipEvidence` ([`directory.rs:189`](../../../../crates/roym_core/src/directory.rs#L189)). Several authorities need several pairs.
6. **One settings record for both roles.** `SynOrgSettings` holds the name, rules, area, categories, contact, dispute path, retention and publication limits ([`directory.rs:83`](../../../../crates/roym_core/src/directory.rs#L83)).
7. **Moderation scopes.** A `moderation-decision` has scope `membership` or `intent` ([`membership.rs:71`](../../../../crates/roym_core/src/membership.rs#L71)). Today the authority signs both.
8. **Text search ranks nothing.** FTS5 is used as a filter only (`rowid IN (… MATCH ?)`, [`text_match.rs:71`](../../../../crates/data_db/src/text_match.rs#L71), [`:80`](../../../../crates/data_db/src/text_match.rs#L80)), and the `relevance` sort falls back to `newest` ([`page.rs:145`](../../../../crates/roym_core/src/browse/page.rs#L145)). Backlog row "`$search` returns rows in id order".
9. **Want and home exchange refusals.** `Answers::Want` is refused ([`transaction.rs:331`](../../../../crates/roym_core/src/transaction.rs#L331)). A set `home_exchange` is refused ([`deal.rs:376`](../../../../crates/roym_core/src/deal.rs#L376), [`deal/sd.rs:248`](../../../../crates/roym_core/src/deal/sd.rs#L248)). `quote.set` already takes the field ([`input.rs:17`](../../../../crates/roym_transaction/src/app/quote_ops/input.rs#L17)). The enquiry has no field that names where the offering was found ([`transaction.rs:142`](../../../../crates/roym_core/src/transaction.rs#L142)).
10. **Outbound calls.** `directory` calls other nodes through `call_remote`, with a 2 s limit ([`remote_call.rs:17`](../../../../crates/roym_directory/src/app/remote_call.rs#L17)), and through the federated query library. The library sends `directory.search` only ([`gather.rs:50`](../../../../crates/roym_federated_query/src/gather.rs#L50)), with `Source { did, pinned_issuer }` ([`gather.rs:30`](../../../../crates/roym_federated_query/src/gather.rs#L30)), at most 8 sources ([`directory.rs:55`](../../../../crates/roym_core/src/directory.rs#L55)), 1 700 ms per source ([`directory.rs:70`](../../../../crates/roym_core/src/directory.rs#L70)) and 3 000 ms of work after the calls ([`directory.rs:73`](../../../../crates/roym_core/src/directory.rs#L73)).
11. **`CallTarget::Service` is a convention.** The host lets every guest call any service ([`capabilities_proxy.rs:50`](../../../../crates/sandbox_wasm/src/host_capabilities/capabilities_proxy.rs#L50)). No test checks which Roym service does it. AGENTS.md says both that `obligation` holds it beside `directory`, and that `directory` is the only one.
12. **A same-node call is internal.** A call from this node to its own service through `CallTarget::Service` arrives as `Caller::Internal`, and `admit` lets it through ([`publication_ops.rs:318`](../../../../crates/roym_directory/src/app/publication_ops.rs#L318), [`admit.rs:47`](../../../../crates/roym_core/src/admit.rs#L47)).
13. **The manifest.** `directory` is `public` with `topology_visibility = "open"` and depends on `catalog` ([`roym.toml:110`](../../../../crates/roym_core/app/roym.toml#L110)). Only `web` depends on it ([`roym.toml:13`](../../../../crates/roym_core/app/roym.toml#L13)). `obligation` lists `mailbox_methods` and wakes every 60 s ([`roym.toml:125`](../../../../crates/roym_core/app/roym.toml#L125)). `transaction` wakes on an event ([`roym.toml:92`](../../../../crates/roym_core/app/roym.toml#L92)). A mailbox is chosen at deploy time (`roymctl app deploy --mailbox <service>=<did|auto>`, [`app.rs:175`](../../../../apps/roymctl/src/commands/app.rs#L175)).
14. **The route table** routes the prefixes `directory.`, `member.`, `credential.` and `revocation.` to `directory` ([`router.rs:60`](../../../../crates/roym_core/src/router.rs#L60)). Since M08E, a service with methods that only siblings or the wake call is routed by exact names ([`router.rs:65`](../../../../crates/roym_core/src/router.rs#L65)).
15. **Events.** A guest records an event with `AppEvents::record_event` ([`lib.rs:208`](../../../../crates/app_host/src/lib.rs#L208)). Only `transaction` does it today ([`cards.rs:55`](../../../../crates/roym_transaction/src/app/cards.rs#L55)). No `match` kind exists.
16. **Wake limits.** A wake runs every 5 to 86 400 s, on at most 8 event kinds, with a call limit of at most 30 000 ms ([`wake.rs:11`](../../../../crates/app_orchestration/src/wake.rs#L11)). The call limit does not extend the guest's own 5 s limit (fact 21; see D-EM-5).
17. **Per-caller wire limits exist.** `obligation` counts every wire call in its caller's slot before it does any work ([`app.rs:48`](../../../../crates/roym_obligation/src/app.rs#L48)). The shop methods and `directory.browse` have none (backlog row).
18. **First contact.** A new conversation still needs one live `prekey-bundle` call to the other node ([`deferred-backlog.md:415`](../../deferred-backlog.md)).
19. **`call-all` blocks a WASM guest.** In the WASM build, `call_all` is one host import that returns only when every call is done ([`guest.rs:393`](../../../../crates/app_host/src/guest.rs#L393)). The guest cannot read its data layer while it waits. The native build could overlap them.
20. **`call-all` slots are shared by the node.** At most 4 guests on one node may wait in `call-all` at once (`call_all_max_waiting_guests`, [`sandbox.rs:117`](../../../../crates/core/src/config/sandbox.rs#L117)). A fifth gets `call-all busy` at once.
21. **The dispatch time limit.** A guest call stops after `dispatch_epoch_timeout_secs`, 5 s by default ([`sandbox.rs:68`](../../../../crates/core/src/config/sandbox.rs#L68)). A parity test asserts that `find` fits: `waves × (FIND_SOURCE_TIMEOUT_MS + 250) + DISPATCH_HEADROOM_MS` = 1 950 + 3 000 = 4 950 ms ([`dual_build_parity/directory.rs:969`](../../../../crates/roym_web/tests/dual_build_parity/directory.rs#L969)).
22. **The client's checking cost.** The library cuts each source's answer to `MAX_CHECKED_PER_SOURCE` (10) before it verifies ([`gather.rs:143`](../../../../crates/roym_federated_query/src/gather.rs#L143)). The measured worst case, 80 results with full evidence, uses about 73 % of the 10 billion instruction limit ([roym-open-foundation](../roym-open-foundation/change.md), Deviations).
23. **A browse read holds a fixed number of rows.** One directory browse read holds at most `DIRECTORY_READ_LIMIT` (200) offerings and `DIRECTORY_ROW_LIMIT` (800) rows ([`browse.rs:65`](../../../../crates/roym_core/src/browse.rs#L65)). With fact 8, a text filter reads the first 200 matches in row-id order.
24. **Three more want refusals.** Beside `IN-6`, M08D added three: the library marks a verified `want` hit refused with `not-an-offering` ([`verify.rs:95`](../../../../crates/roym_federated_query/src/verify.rs#L95)), the backup import refuses a want ([`backup.rs:117`](../../../../crates/roym_directory/src/app/backup.rs#L117)), and `directory.browse` with `kind: want` answers an empty page ([`browse_ops.rs:59`](../../../../crates/roym_directory/src/app/browse_ops.rs#L59)).
25. **`CallTarget::Service` in the source.** Every Roym crate's generated `bindings.rs` names it, and so does the test proxy ([`testing.rs:511`](../../../../crates/roym_core/src/testing.rs#L511)). A source scan must leave both out.

### Services after the split

Every Roym node deploys all three services, as it deploys `directory` today. An authority or an exchange is active only when its settings exist. That is how a SynOrg runs one role without the other (EM-2).

| Service | Visibility | Mailbox | `depends_on` | Calls other nodes | Wake |
| --- | --- | --- | --- | --- | --- |
| `membership` | `public`, topology `open` | no | none | never | none |
| `exchange` | `public`, topology `open` | no | `catalog`, `inbox` | authorities in its policy, its friends, the person's exchanges, shops, `inbox` services | `exchange.drive`: every 60 s, and on `membership.status` and `exchange.job` |
| `inbox` | `public` | optional, `mailbox_methods` = its `invoke` | none | never | none |

- `web` depends on `membership`, `exchange` and `inbox` in place of `directory`.
- `exchange` depends on `catalog` because publishing reads the person's own signed intent, as `directory` does today. It depends on `inbox` because it pushes the person's list of exchanges to it.
- `membership` depends on nothing, as the overview requires ("An authority depends on nothing").
- Only `exchange` and `obligation` call other nodes (EM-3). The federated query library is linked only by `exchange`.

**What moves where.**

| Today in `roym_directory` | After |
| --- | --- |
| `synorg.rs`: settings, info, members | Authority fields to `membership`; index fields to `exchange` |
| `credential_ops.rs`, `moderation_ops.rs`, `standing.rs` | `membership` (the intent scope of `moderation_ops` moves to `exchange`) |
| `publication_ops.rs`, `search_ops.rs`, `browse_ops.rs`, `thumbnail_ops.rs`, `checked_page.rs` | `exchange`, server half |
| `client_sources.rs`, `client_find.rs`, `client_runs.rs`, `held.rs`, `shop_call.rs`, `shop_browse.rs`, `remote_call.rs` | `exchange`, client half |
| `backup.rs` | split in two |

New crates: `crates/roym_membership` (`syneroym-roym-membership`), `crates/roym_exchange` (`syneroym-roym-exchange`) and `crates/roym_inbox` (`syneroym-roym-inbox`). `crates/roym_directory` is deleted. The product is not released, so there is no migration: a `directory` backup bundle is refused by name.

This design puts the client half in `exchange`. [Question 1](#open-questions) asks the owner to confirm.

### The membership authority

**Methods.** Every method is local and owner-only, except the three wire methods.

| Method | Wire | From today |
| --- | --- | --- |
| `membership.settings`, `.set-settings` | local | `directory.settings` (authority fields) |
| `membership.info` | `Open` | `directory.info` (authority part) |
| `member.add`, `.remove`, `.list` | local | same names |
| `credential.issue`, `.list` | local | same |
| `revocation.issue`, `.list` | local | same |
| `member.suspend`, `.lift`, `.decisions` | local | same; scope `membership` only (EM-15) |
| `membership.status` | `Open` | `directory.standing` |
| `membership.changes` | `VerifiedOnly`, caller on the reader list | new |
| `membership.readers`, `.add-reader`, `.remove-reader` | local | new: the reader list of the changes feed ([question 3](#open-questions)) |
| `membership.export`, `.import`, `.signing-status`, `.install-signing-certificate`, `.ping` | local | as today |

**Settings.** `AuthoritySettings { name, rules, area, categories, support_contact, dispute_path }`. The checks on a credential's scope stay (`CategoryOutsideSynOrg`). `retention_secs` and `publication_limits` move to the exchange.

**`membership.info`** answers `{ name, rules, area, categories, support_contact, dispute_path, member_count, issuer_did, signing_did }`, or `null` when there are no settings. It is today's `DirectoryInfoOutput` without `retention_secs`.

**Status rows.** As today ([`standing.rs:41`](../../../../crates/roym_directory/src/app/standing.rs#L41)), with two changes:

- A row whose evidence becomes empty stays, with empty evidence, so that the feed reports the change. Such rows are deleted after 30 days.
- The collection gets an index on `updated_at_secs`.

**`membership.changes`.**

```text
input  { since_secs: u64, after_member: string?, limit: u32? }   // limit 1..=100, default 100
output {
  issuer_did:  string
  members:     [ { member_did, evidence: MembershipEvidence, updated_at_secs } ]
  next:        { since_secs, after_member }?    // absent on the last page
  reload:      bool        // since_secs is older than now - 30 days
  answered_at_secs: u64
}
```

- Rows are read in the order `(updated_at_secs, member_did)`, starting after `(since_secs, after_member)`. Passing `next` back continues the same pass, so no member is skipped inside one second.
- A page ends at 100 members, or before the member that would pass 512 KiB of JSON. One member's evidence is at most 4 credentials, their revocations and 8 decisions ([`membership.rs:24`](../../../../crates/roym_core/src/membership.rs#L24)).
- `since_secs = 0` returns every row: this is the full read.
- The times are the authority's own clock. A reader asks again from its last seen `updated_at_secs` minus 60 s (replaced by D-EM-6: from the first page's `answered_at_secs` minus 60 s). A small step back of the authority's clock then loses nothing, and a member read twice is harmless, because the reader's write is the same.
- A member who changed during a pass is read again in a later pass. That is harmless.

**The event.** After each status rebuild, `membership` records `membership.status` with the member DID as subject (EM-8). An exchange on the same node wakes on it.

### Exchange settings and the publishing policy

```text
ExchangeSettings {
  name, rules, area, categories, support_contact, dispute_path   // as SynOrgSettings
  retention_secs, publication_limits                            // as SynOrgSettings
  policy:              PublishingPolicy
  status_cache_secs: u64            // 60..=86_400, default 900
  friends:             [FriendRef]    // 0..=4 (question 8)
}
PublishingPolicy {
  mode:        "open" | "members"
  authorities: [AuthorityRef]         // members: 1..=8; open: 0..=8
}
AuthorityRef { address: string, issuer_did: string, label: string }
FriendRef    { address: string, label: string }
```

- `address` is the routing id of the authority's `membership` service, or of the friend's `exchange` service.
- **Adding an authority.** ~~`exchange.add-authority { address, issuer_did? }` calls `membership.info` and pins its `issuer_did`, as `directory.add-source` pins an issuer today.~~ (Replaced by D-EM-10: there is no such method. `exchange.set-settings` takes the remote authorities and checks each new one with `membership.info`.) A later answer never changes the pin. The operator sees the authority's name and DID before saving.
- **When one SynOrg runs both roles,** the Hub's setup adds its own authority to the policy, in mode `members`, in one action. That keeps today's behaviour as the default for such a SynOrg.
- **No default policy (EM-10).** `exchange.set-settings` refuses settings without `policy`, with `-32602`. So an exchange never becomes `open` by accident. `roymctl roym exchange serve` on a node with authority settings fills mode `members` with the own authority. On any other node it needs an explicit `--open`.
- **Admission (EM-9).** For an intent of owner M, in mode `members`:
  1. For each listed authority A, take the cached row `(A, M)`. Read it again first if it is missing or older than `status_cache_secs` (EM-13).
  2. Evaluate it with `pinned_issuer = A.issuer_did`, `member_did = M`, and `IntentRef { categories, areas }`. For an offering, `areas` are its service areas. For a want, it is its one area.
  3. Admit when at least one verdict is `Valid`. Otherwise refuse with `{ admission: "not-admitted", verdicts: [{ authority, verdict }] }`.
- **Mode `open`** checks no membership status. An open publish makes no authority call; results carry whatever membership status the drive already cached. A non-valid verdict does not refuse.
- **Listing.** In mode `members`, an index row is listed only inside the window that the cached membership status allows: the union of the valid windows of the listed authorities. In mode `open` it is listed while the intent is active. In both modes, a want is listed only until its close time, and a hidden intent (EM-15) is not listed.

**The exchange's own moderation (EM-15).** `exchange.hide { intent_id, rule, reason, until_secs? }` and `exchange.unhide { decision_record_id }` sign a `moderation-decision` of scope `intent` with the exchange owner as signer. `exchange.decisions` lists them. A publisher whose republish meets an active decision gets `hidden-by-exchange` with the decision in `data`. An authority's `member.suspend` refuses scope `intent` with `scope-not-supported`.

### The status cache

Two collections in `exchange`:

- `status_cache`, keyed `<issuer_did>|<member_did>`: `{ authority_address (not stored: the row is found by its issuer, and the authority's address is in the policy), issuer_did, member_did, evidence, authority_updated_at_secs, read_at_secs }`.
- `authority_state`, keyed `<issuer_did>`: `{ address, since_secs, after_member, full_after_member?, last_ok_secs, last_error, last_full_secs }`. It has two cursors: `(since_secs, after_member)` for the change reads, and `full_after_member` for a full read in progress. So the change reads go on during a full read.

The cache is read again in four ways:

1. **On publish** (EM-13). ~~One `call-all` to `membership.status` on each listed authority~~ (replaced: plain calls in policy order, own authority first, see Deviations) whose row for the owner is missing or stale. The call comes from a verified publisher and counts against the publication limits, so a stranger cannot use it to make the exchange call out without limit.
2. **On the drive.** For each authority whose `last_ok_secs` is older than `status_cache_secs`: call `membership.changes` from `since_secs - 60`, write each row, and rewrite the listed windows of each changed member's index rows (today's `rewrite_listed_windows`). One round reads one page from every due authority in one `call-all` (F1b: the own authority is read first, alone, then all due remote authorities in one batch of at most 8). One drive runs at most 5 rounds; the next drive continues. So up to 500 changed members of one authority are read in one drive (EM-11).
3. **Full read.** When the feed answers `reload: true`, and every 24 hours: read from `since_secs = 0` to the end, with its own cursor, one page per round beside the change read. At the end, delete the cache rows of that authority that the full read did not return.
4. **Never on search** (EM-13). An anonymous search makes no outbound call.

**The same node (EM-12).** The exchange's wake runs on `membership.status`. The drive then reads the feed of the authority whose `issuer_did` is this installation's owner, whatever `last_ok_secs` says. (F1b: the drive reads every listed authority; the own one is still found by its issuer DID, D-F1b-1 of the F1b plan, and is read first and alone.) It is the same feed call, so both cases share one code path. The call arrives at `membership` as `Caller::Internal` (fact 12). This replaces the overview's note "the same code path, with a cache time of 0": a cache time of 0 would put an authority call on every anonymous search.

**How fast a removal shows.** On the same node: one drive, a few seconds. On another node: at most `status_cache_secs` plus one drive period (60 s) plus the time to read the pages. The client's own check (EM-17) shows a revocation at its next look, as the overview requires.

**An authority that cannot be reached** (EM-14). Each row keeps `read_at_secs`. F1a has no stale guard: a row counts until a read replaces it. ~~In F1b a member's cached status counts as stale when the authority's `last_ok_secs` is older than 24 hours~~ (replaced by D-EM-9: an authority as a whole is stale when it has given no good answer for `max(24 hours, 2 × status_cache_secs)`, counted from `last_ok_secs`, or from `first_seen_secs` when it never answered), not when the row's own `read_at_secs` is old ([question 4](#open-questions)). `exchange.info` lists each authority with `last_ok_secs`.

**The authority's clock.** The reader asks again from 60 s before its last seen time (replaced by D-EM-6: 60 s before the first page of its last pass), so a step back of the authority's clock of up to 60 s loses nothing. A larger step back can hide changes until the next full read, at most 24 hours later.

**The drive's order and time.** `exchange.drive` has a wake call limit of at most 30 s (fact 16). It starts no new work after 20 s (replaced by D-EM-5: 3 s, wake `timeout_ms` 5 000), and it works in this order: feed reads, then withdrawals to send, then match jobs, then the notification queue, then forwarded wants, then `inbox.set-allowed`. Work that does not fit waits for the next drive.

### Publishing to an exchange

`exchange.publish` (`VerifiedOnly`) is today's `directory.publish` ([`publication_ops.rs:149`](../../../../crates/roym_directory/src/app/publication_ops.rs#L149)), with these changes:

- **Wants are taken** (EM-21). The `want-not-published` refusal goes. A want is refused with `want-closed` when its `closes_at_secs` has passed. The three want refusals of fact 24 go too: the library accepts a verified want hit when the query asked `kind: want`, and still refuses it as `not-an-offering` for `kind: offer`, so the Hub never draws a want as an offering; `exchange.import` takes wants; `exchange.search` answers wants for `kind: want`. The verify path already checks the `IN-5` rules, including the approximate area (EM-22).
- **The policy decides admission** (EM-9), in place of `require_member`.
- **The index row of a want** holds its kind, categories, area box, `gives` kinds, budget and `closes_at_secs`, beside the columns an offering row has.
- **Matching is queued.** After the write, the exchange adds a row to `match_jobs` and records an `exchange.job` event, which wakes the drive (EM-29).
- **The answer to a want** carries `first_page`: one page (at most 20) of this exchange's own offerings that pass the hard filters for the want (`IM-9`). Friends' matches come later, as notifications (`IM-12`). The wanter's node passes `first_page` through the same checks and labels as `exchange.find`, within the same bound (EM-19).
- **Limits.** Wants and offerings share one publication budget per publisher.

On the person's node, `exchange.publish-to-source` takes wants too (refusal 2 of `IN-6` goes), and a record forward takes a want (refusal 3 goes). The client half records each successful publish in `published_to` (`intent_id`, exchange address, `record_id`, time). Closing a want and the home exchange read it.

### One query: `exchange.search`

`exchange.search` is today's `directory.browse` ([`browse_ops.rs:56`](../../../../crates/roym_directory/src/app/browse_ops.rs#L56)), with these changes. `directory.search` and `SearchQuery` are removed ([question 2](#open-questions)).

- **New query fields** (EM-20):
  - `include_unpriced: bool` and `include_remote: bool`. The shop change's note on `IM-3` defines them.
  - `in_return: [InReturnEntry]?`. Each entry has the same fields as a want's `GiveEntry` (`currency { methods }`, `eep`, `goods-or-service { categories }`). For `kind: offer`, it is what the searcher can give, checked against each offering's `accepts`. For `kind: want`, it is what the searcher accepts, checked against each want's `gives`. The rule is `IM-3` and `IM-4`.
- **The input** is `{ query, hops?, budget_ms?, visited? }`. [One search path](#one-search-path-for-the-client-and-the-exchange) describes the three path fields. They are not part of the browse query, because `shop.browse` uses the same query and never forwards.
- **`kind: want`** answers wants. A want's `budget` answers the price filter in the same currency.
- **Membership status in the answer.** The page carries `memberships: [{ member_did, issuer_did, evidence }]`, once for each pair. It holds only pairs whose cached verdict is valid, at most 2 authorities for each member, in policy order. This replaces one `MembershipEvidence` per result.
- **The answer** names `source` (this exchange's routing id) and `friends` (the friends' routing ids). With forwarding, it also has `parts` (see [One search path](#one-search-path-for-the-client-and-the-exchange)).
- **Relevance.** `IM-6` needs a text score. Today FTS5 ranks nothing (fact 8). A score computed in the guest over the rows it read does not work: one read holds at most 200 offerings, in row-id order (fact 23), so for a common word the best matches may never be read. So the data layer gets a ranked text read, in the WIT interface and in `data_db`, so that both builds have it: an order by the FTS5 `bm25` score of the `$search` condition, with the score in each result. The score comes from the trigram index when the query has a word of three or more letters, and from the word index otherwise. The other index stays a filter. The exchange reads the top 200 by text score, then adds distance and freshness in the guest (`IM-6`). Its cursor is a position in that ranked set. A `bm25` score depends on the whole index, so a new publication can move results between pages. A result may then show twice or be missed across pages. This is accepted for relevance order; the other orders keep stable cursors.
- **Per-caller limit.** A verified caller's searches count in a slot, as in `obligation` (fact 17). An anonymous search stays without a per-caller limit, but it makes no outbound call.

### One search path for the client and the exchange

The person's client and an exchange search in the same way, with the same code in `roym_federated_query` ([question 1](#open-questions)). Each one has a **local source** and a list of **remote sources**:

| | Local source | Remote sources | Checks each result | Forwards |
| --- | --- | --- | --- | --- |
| The client (`exchange.find`) | empty in M08F | the person's exchanges, up to 8 | yes: signatures, membership status and trust labels (EM-16) | always, with the hop count the person chose |
| An exchange (`exchange.search`) | its own index | its friends, up to 4 | only size, and that the results parse | only for a verified caller, on the first page |

The client's local source is empty in M08F. Roym's only favourites are favourite contacts ([`contacts.rs:34`](../../../../crates/roym_profile/src/app/contacts.rs#L34)), and there is no store of saved offerings. When one exists, it becomes the client's local source with no change to the search code.

**The request.** Beside the query, `exchange.search` takes three fields:

- `hops`: how many more times this request may be forwarded. A source that gets `hops: h` forwards with `h - 1`. A source with `hops: 0` answers from its local source only. When `hops` is absent, or the caller is anonymous, it counts as 0. An exchange lowers it to its own `max_hops` setting (0 to `MAX_HOPS`, default 1, [question 17](#open-questions)). `MAX_HOPS` is 1 in M08F. The client chooses `hops` for each search, 0 or 1, default 1.
- `budget_ms`: how long the caller waits for this answer, counted from when it sent the request. When it is absent, it is `BASE_MS`. A value above `BASE_MS + max_hops × HOP_MS` is lowered to it, so a caller cannot make the exchange wait past its own call limit.
- `visited`: the routing ids of the exchanges this request has passed. An exchange adds its own and never forwards to one in the list. It holds only the request's path ([Security notes](#security-notes)). A list with more than 8 entries, or with an entry that is not a `did:key`, is refused with `-32602`. The cap is a fixed 8, not `MAX_HOPS`, so a later raise of `MAX_HOPS` does not make older exchanges refuse newer requests.

**Time.** One rule covers every hop count:

- The client gives each of its exchanges `budget_ms = BASE_MS + hops * HOP_MS`. With `BASE_MS` 1 700 ms and `HOP_MS` 700 ms, one hop gives 2 400 ms.
- A source that forwards works in this order, in both builds. In the WASM build a guest cannot read its data while it waits in `call-all` (fact 19), so the two steps cannot overlap.
  1. It runs its own search first.
  2. It then calls its remote sources in one `call-all`, with `timeout_ms = budget − elapsed − HOP_MS`, and gives each one `budget_ms` equal to the same value. `elapsed` is the time its own search took. The `HOP_MS` that it keeps covers the transfers and the merge.
  3. If less than 200 ms (`MIN_FORWARD_MS`) is left, it does not forward. It names each remote source `timed-out`.
  4. It answers as soon as every remote source has answered, or when the `call-all` limit ends, with what it has.
- So a slow friend never holds back an exchange's own results. The exchange answers before its caller stops waiting (EM-35). The F5 plan measures the worst own-search time on the WASM build. If it often leaves less than `MIN_FORWARD_MS`, F5 raises `BASE_MS`, within the rule below.
- A budget is a time left, not a clock time, so the nodes need no shared clock.
- **The dispatch time limit.** `FIND_SOURCE_TIMEOUT_MS` goes. Its place in the time rule is taken by the largest budget: `waves × (BASE_MS + MAX_HOPS × HOP_MS + 250) + DISPATCH_HEADROOM_MS < dispatch_epoch_timeout_secs × 1000`. The parity test of fact 21 asserts this rule with `MAX_HOPS`. With `MAX_HOPS` 1 it gives 2 400 + 250 + 2 300 = 4 950 ms. With `MAX_HOPS` 2 it would give 5 650 ms and break the 5 s limit. This is one reason `MAX_HOPS` is 1 in M08F ([question 17](#open-questions)).

**The merge.** The local source comes first, in its own order. Then come the remote sources' results, one from each source in turn, each in its own order, up to the cap for each source (10). A remote source's part holds at most 10 results in total, its own and its nested parts' together, chosen by the same merge rule inside the part. With `MAX_HOPS` 1, a friend's part holds only that friend's own results. Every result names its exchanges in its list `sources`. The same intent version from several sources appears once, with every source listed. The first source in merge order is its **first source**; `home_exchange` and `found_at` use it ([The home exchange](#the-home-exchange)). `parts: [{ source, outcome, next_cursor, parts? }]` names each remote source's outcome (`ok`, `timed-out`, `not-found`, `refused`, `rate-limited`, `unreadable`, `not-started`) and gives a cursor to page that source directly. A forwarded answer's own `parts` stay inside its part, so the client sees every outcome on the path.

**Answer size.** A forwarding exchange's answer stays within 768 KiB. It builds its own page first with the existing page builder, with a cap of 352 KiB. A friend cuts its own answer to 96 KiB by whole results, and the forwarding exchange does not cut it again. Forwarded searches ask `thumbnails: false`, so only the exchange's own results carry thumbnails. The answer's `memberships` list holds the pairs of the exchange's own results, and each friend part holds the pairs of that friend's results, still at most 2 for each member. An exchange that does not forward keeps the full 768 KiB for its own page. A test fills 4 friend parts and the own page.

**What the client checks.** The client parses every part and merges and removes duplicates first. Parsing is cheap compared with signature checks. It then verifies only the results that enter the merged page: at most `MAX_SEARCH_RESULTS` (50). When a result fails, it takes the next candidate, until `MAX_REFUSED_RESULTS` (20) results have failed. So one `find` verifies at most 70 envelopes, whatever the hop count (EM-19). This replaces today's cut to 10 for each source before checking (fact 22). With that cut, the friends' results would always be cut, because the exchange's own results come first.

### The search client (client half)

These methods are local and owner-only. `web` routes them.

| Method | From today | Change |
| --- | --- | --- |
| `exchange.sources`, `.add-source`, `.remove-source`, `.probe-info` | `directory.*` | A source has no pinned issuer. Adding or removing a source pushes the list to `inbox`. |
| `trust.list`, `trust.add`, `trust.remove` | new | The trusted authorities: `{ address, issuer_did, label }`, at most 16. `trust.add` calls `membership.info` and pins `issuer_did`. |
| `exchange.find` | `directory.find` | Takes `BrowseQuery`. Runs `exchange.search` on up to 8 exchanges through the library. |
| `exchange.run-envelope` | `directory.run-envelope` | none |
| `exchange.browse-source` | `directory.browse-source` | none |
| `exchange.shop-browse`, `exchange.shop-call` | `directory.*` | moved unchanged |
| `exchange.check-status` | `directory.check-standing` | Takes `{ issuer_did, member_did }`, and calls the trusted authority's `membership.status` (EM-17). |
| `exchange.memberships` | `directory.memberships` | none |
| `exchange.publish-to-source` | `directory.publish-to-source` | takes wants; records `published_to` |
| `exchange.published-to` | new | lists `published_to` for one intent |

**The library** (`roym_federated_query`) changes:

- `Source { did, pinned_issuer }` becomes `Source { address }`. `find` takes the list of trusted issuer DIDs.
- The request is `exchange.search` with the browse query, in place of `directory.search` (fact 10). This closes the backlog row "The federated query library runs only `directory.search`".
- Each result is checked with the status pairs the page carries for its owner. The client verifies a pair only when its issuer is trusted, and each pair only once for one page. The label is: the verdict of a trusted issuer's pair, when there is one; else `unknown-authority`, when the page carries a pair from an issuer that is not trusted; else `no-credential` (EM-16). A pair from an issuer that is not trusted is not verified, because its label is never positive. This keeps the evidence cost inside the measured bound of fact 22.
- `find` takes a local source and a list of remote sources, so the exchange's forwarding (F5) uses the same function. The exchange's forwarding parses and merges only; the client also verifies.
- The merge is the rule of [One search path](#one-search-path-for-the-client-and-the-exchange). It stays round robin across remote sources, and it keeps every result's `source`.

**Trust when adding an exchange.** `exchange.info` names the authorities in its policy. The Hub offers them for the trust list at that moment, each with its own box, not ticked ([question 16](#open-questions)).

**The `inbox` list.** The list holds every exchange in the sources and every exchange in `published_to` with a live publication. So a person is notified only by an exchange they use. After each change to either list, and on each drive, `exchange` calls `inbox.set-allowed { exchanges: [address] }` as a sibling. The drive's call repairs a list that a crash left behind.

### Wants and bids

The overview's "Two ways to start an exchange" gives the flow. This is what M08F builds.

1. **Publish.** The wanter's node saves a want (built in M08D) and publishes it to chosen exchanges (EM-21).
2. **Find.** A giver finds the want by `exchange.find` with `kind: want`, or gets it in a match notification when their offering opted in (EM-31). The Hub shows the want through the want display hook point (`ML-26`).
3. **Bid.** The giver opens a conversation with the want's `conversation_address` and sends a quote whose `answers` is `{ kind: "want", intent_id, record_id }` (EM-23). The giver is the quote author, as the overview says. `home_exchange` is the want's source exchange (EM-28).
4. **On the wanter's node,** `transaction` takes the bid only when the want is the node's own (`intent.get` through `catalog`), active, and not past `closes_at_secs` when the quote card arrives. Otherwise the drive declines it with a `deal-decline` record of code `want-closed` or `want-unknown`, as the owner's node declines an as-listed enquiry on its own today ([`decline.rs:24`](../../../../crates/roym_core/src/transaction/decline.rs#L24)). A bid on an older version of the want is taken and labelled "answers an earlier version".
5. **Compare.** `transaction.bids { intent_id }` (EM-24):

   ```text
   output {
     intent_id, latest_record_id
     bids: [ {
       conversation, bidder_did, quote_id, sequence, state,
       answers_record_id,
       gives: [CommitmentView], receives: [CommitmentView],   // from the wanter's side
       totals: { gives_minor, receives_minor, currency }, difference_minor,
       quote_expires_at_secs,
       notices: [ "kind-not-in-gives" | "answers-earlier-version" ]
     } ]
   }
   ```

   `kind-not-in-gives` marks a bid that asks the wanter to give a resource kind its want does not list. It is a notice, not a refusal (principle 1).
6. **Revise.** "Suggest changes" sends a message, as today. The bidder answers with a new quote version, which replaces the old one in the list (EM-25).
7. **Accept and decline.** `agreement.accept` and `deal.decline`, as today. Several accepted bids are several agreements (EM-26).
8. **Close** ([question 6](#open-questions)). The Hub calls one local method, `transaction.close-want { intent_id }`. Each step can be repeated safely, so a node that stops between steps finishes on the next call or drive.
   1. `transaction` asks `catalog` to save the withdrawn version of the want (`transaction` already depends on `catalog`).
   2. It declines each open bid in `transaction.bids` with a `deal-decline` of code `want-closed`.
   3. The publishing is left to the `exchange` drive. For each live `published_to` row of a want, the drive compares the published `record_id` with the want's latest version in `catalog`. It sends a newer withdrawn version to that exchange and retries until the exchange takes it. An exchange that is offline gets the withdrawal when it comes back.

   A want also leaves every exchange at its close time, with no call.

**`answers.kind = "want"`** stops being refused (fact 9). Nothing else in the quote changes. The bid count is [question 5](#open-questions).

### The home exchange

`home_exchange` is visible in the quote and is part of the agreement ([roym-agreements](../roym-agreements/change.md)). M08F sets it. M08G pairs opinions there.

- **Want-Bid.** The bidder's node writes the want's source exchange: the first source of the search result (the first in merge order, so the person's own exchange before a friend), or the `source_exchange` of the match notification. The Hub shows that name on the bid form. For a result that came through a friend, that is the friend, not the exchange that relayed it (overview, `VX-52`).
- **List-Search.** The quote author does not know where the other side found the offering. So `EnquiryPayload` gains `found_at: string?`, the first source of the result, signed by the person who sends the enquiry. A tap "Agree as listed" is an enquiry, so it carries it too. The quote author's node copies `found_at` into `home_exchange` only when `published_to` shows that it published that offering there. Otherwise the field stays absent, and the deal has no home exchange.
- The `HomeExchangeNotSupported` check goes (fact 9). The value must be a `did:key`.

### Matching at the exchange

[roym-intent-matching](../roym-intent-matching/change.md) owns the rules: which pairs match (`IM-3` to `IM-5`, `IM-21`), the order (`IM-6` to `IM-8`), and when a match is found (`IM-9` to `IM-13`). This section gives only the storage and the flow.

- **`standing_wants`:** this exchange's own published wants and the wants its friends forwarded, with categories, area box, `gives` kinds, budget, `closes_at_secs` and, for a forwarded want, the forwarding exchange. Indexed on category and close time.
- **`match_jobs`:** one row for each published or changed intent version. The drive takes jobs in order. A job for an offering version reads the standing wants in its category subtree and area box, at most 500, and applies the hard filters. A job for a want version reads at most 500 of this exchange's offerings in its categories and area box, and notifies the offerers who opted in. The drive takes jobs until its time budget ends (see [The status cache](#the-status-cache), "The drive's order and time").
- **`notify_queue`:** one row for each notification to send: the target `inbox_address`, the idempotency key, the matched intent's record id, `ttl_until_secs`, the state and the attempts. The drive sends rows through the outbox. The idempotency key is `(want_id, offering_id, offering_record_id)` (`IM-14`). The time to live is the shorter of the want's remaining time and the mailbox's maximum (`IM-15`). A receiver with no mailbox gets the call when both nodes are online, as for `obligation` with no mailbox.
- **Bounds** (EM-29): at most 500 standing wants for each offering version, at most 500 offerings for each want version, at most 50 notifications for each version, and at most 20 a day for one exchange and one receiver ([question 11](#open-questions)). A cut is counted in `exchange.info`.
- **A forwarded want** is matched as if it were published at this exchange, and a match is sent to the forwarding exchange with `exchange.forwarded-match` (EM-38). The forwarding exchange then notifies the wanter.
- **Close.** A withdrawn version or the close time removes the want from `standing_wants`, from every queued job and from `notify_queue`, and forwards the withdrawal to each friend that holds it (`IM-13`).

**The want-reach policy** (EM-42). One function decides, for a want held at this exchange, which friends get it and which offerers are notified. Its input is the want, its matches so far, how long it has been open, and this exchange's settings. M08F ships only the default policy. A later policy can widen the reach step by step, for example "this exchange's offerers first; then, while the want is still open after some hours, the friends". Every policy keeps three rules:

1. Only an intent that carries `inbox_address` is notified (EM-31).
2. A person is notified only by an exchange they search or published to. To reach the offerers of another exchange, a policy sends the want to that exchange, which notifies its own offerers.
3. A policy reads only what the exchange holds. The exchange cannot see whether a deal happened, because it holds no deal data. It can see whether the want is still open. Closing a want (question 6) stops every policy.

**Sending.** Every call to another node that may wait (a notification, a forwarded want, a forwarded match, a withdrawal) goes through the host's queued call, `AppQueued::enqueue_tracked` ([`lib.rs:178`](../../../../crates/app_host/src/lib.rs#L178)), as `obligation` does ([`outbox.rs:133`](../../../../crates/roym_obligation/src/app/drive/outbox.rs#L133)). The host chooses direct delivery or the receiver's mailbox. No Roym code reaches a mailbox in another way. So a later, lighter mailbox mode (the "knocks" that the owner is exploring) changes only the host, not `exchange` or `inbox`.

### The `inbox` service

`inbox` receives match notifications and does nothing else. It holds no keys and calls no other service. It writes only its own collections and the event bus.

**`inbox.notify`** (wire, `VerifiedOnly`, mailbox-eligible):

```text
input {
  key:            { want_id, offering_id, offering_record_id }
  role:           "wanter" | "offerer"     // whose intent on this node matched
  own_intent_id:  string                   // the receiver's want (wanter) or offering (offerer)
  matched:        string                   // the other side's signed intent envelope
  source_exchange: string                  // where `matched` is published
}
output {}                                  // no data, as every mailbox-eligible method
```

Checks, in this order:

1. The caller DID is in the allow-list that `exchange` pushed, or the caller is `Caller::Internal` (an exchange on the same node, fact 12). Otherwise `not-my-exchange` (`IM-16`).
2. The caller's daily slot is not full: 20 a day ([question 11](#open-questions)). The slot key is the caller DID, or `internal`. Otherwise `rate-limited`.
3. The request is at most 80 KiB. Otherwise `too-large`.
4. `own_intent_id` is not muted (EM-32). Otherwise `muted`.
5. The key was not stored before. A repeat answers `{}` with no new effect (`IM-14`).
6. `matched` verifies (`intent::verify_envelope`). Otherwise `not-verified`.

Then it stores the row in `notifications` and records one `inbox.match` event with `own_intent_id` as subject (`IM-18`).

Local methods: `inbox.list { after?, limit? }`, `inbox.mark-seen { ids }`, `inbox.mute { intent_id }`, `inbox.unmute { intent_id }`, `inbox.mutes`. `inbox.set-allowed` is called only by `exchange`, so the route table does not route it (fact 14). Rows are kept for 30 days, at most 500, and are pruned on write.

When the exchange gets `muted`, it stops sending for that `(receiver, intent)` pair until the intent's next version.

**Deployment.** `inbox` is `public`, because only a public service can have a mailbox. A mailbox is optional and chosen at deploy time, as for `obligation` (its open question 13). Without one, a notification to an offline node waits in the exchange's outbox until both are online.

**The caller check.** The router sets a verified caller's DID to the calling service's member master DID ([`io.rs:243`](../../../../crates/router/src/route_handler/io.rs#L243)). A service's routing id is its member master DID too ([`admit.rs:83`](../../../../crates/roym_core/src/admit.rs#L83)). So the allow-list holds routing ids and compares them with the caller DID. This holds on both delivery paths. A guest call travels under its service's member master DID ([`remote_dispatch.rs:207`](../../../../crates/router/src/proxy/tests/remote_dispatch.rs#L207)). A call that a mailbox delivers gets the sealed sender's certificate master DID ([`mailbox_pull/message.rs:55`](../../../../crates/router/src/mailbox_pull/message.rs#L55)). F4 adds a one-node test for the internal case and a two-node test of `inbox.notify` with the allow-list.

### Friend exchanges

- **Settings.** 0 to 4 friends ([question 8](#open-questions)), each with a routing id and a label, and `max_hops`, 0 to `MAX_HOPS` (1 in M08F), default 1 ([question 17](#open-questions)). A friendship has a direction. B answers A's forwarded searches if B's own limits allow. B keeps A's forwarded wants only when A is on B's own friend list (EM-38).
- **Forwarded search** (EM-33). When the caller is verified, the query has no cursor and `hops` is 1 or more, the exchange sends the same query with `thumbnails: false` to every friend not in `visited`, in one `call-all`, by the rules of [One search path](#one-search-path-for-the-client-and-the-exchange). It runs its own search first, then calls its friends with the time that is left.
- **The answer** follows the merge of [One search path](#one-search-path-for-the-client-and-the-exchange), with at most 10 results from each friend. Each friend's part names its outcome and a cursor to page that friend directly (EM-35, EM-36).
- **The forwarding exchange does not verify friends' results.** It checks only their size and that they parse. The client verifies every result (overview, principle 3). Verifying twice would cost the forwarding exchange's instruction budget for no gain in trust.
- **A search with `hops: 0`** is answered from the exchange's own index only (EM-34). A friend sees the exchange that forwarded to it, not the client.
- **Limits** (EM-37): a friend takes at most 60 forwarded searches a minute from one forwarding exchange. An exchange forwards at most 10 searches a minute for one verified caller. It also starts at most one forwarded search in each 2 seconds across all callers, with a conditional write of one `node_state` row for each time step, so two searches cannot both take the same step. A forwarded call waits less than 1.75 s, so forwarded searches hold at most 2 of the node's 4 `call-all` slots (fact 20). Over a limit, the answer has the exchange's own results and every friend part says `rate-limited`.
- **Forwarded wants.** After it publishes a want, the drive sends it to each friend with `exchange.forward-want { envelope }`. A friend keeps at most 1 000 forwarded wants from one forwarding exchange. It matches the want at once against its own offerings, and later against each new offering. Every match goes back with `exchange.forwarded-match { want_id, matched, source_exchange }`. The forwarding exchange takes it only from a friend that it sent that want to.

A friend uses a forwarded want only to find matches. It does not list it in its own want search, and it does not notify its own offerers ([question 9](#open-questions)). A later want-reach policy (EM-42) is where that can change.

### Wire-reachable methods

| Service | Method | Rule | Mailbox | Notes |
| --- | --- | --- | --- | --- |
| `membership` | `membership.info` | `Open` | no | `null` with no settings |
| `membership` | `membership.status` | `Open` | no | from `directory.standing` |
| `membership` | `membership.changes` | `VerifiedOnly`, caller on the reader list | no | a same-node call is internal |
| `exchange` | `exchange.info` | `Open` | no | policy, authorities with `last_ok_secs`, friends, `status_cache_secs`, counts of cut matches |
| `exchange` | `exchange.search` | `Open` | no | forwards only for a verified caller |
| `exchange` | `exchange.publish` | `VerifiedOnly` | no | offerings and wants |
| `exchange` | `exchange.forward-want` | `VerifiedOnly`, caller is a friend | no | |
| `exchange` | `exchange.forwarded-match` | `VerifiedOnly`, caller is a friend that holds the want | no | |
| `inbox` | `inbox.notify` | `VerifiedOnly`, caller on the allow-list | yes | |

Every wire method ignores unknown input fields (`OF-18`). Every wire method of `exchange` and `inbox` counts its verified caller in a slot before it does any work, as `obligation` does.

**The route table.** `web` routes, by exact name or by a prefix that holds only person-facing methods: `membership.` (except `.changes`, which is wire only), `member.`, `credential.`, `revocation.`, `trust.`, the client-half methods of `exchange.`, the server-half owner methods of `exchange.` (settings, authorities, friends, publications, `hide`, `unhide`, `decisions`, limits, export, import), and `inbox.list`, `.mark-seen`, `.mute`, `.unmute`, `.mutes`. It does not route `exchange.drive` or `inbox.set-allowed`.

### First values

All are first values to tune. They are constants in `roym_core`, except where the column says "setting".

| What | Value |
| --- | --- |
| `status_cache_secs` | setting, 60 to 86 400, default 900 (overview's 15 minutes) |
| Full read of each authority's feed | every 24 h |
| `STATUS_STALE_SECS`: a row not read again stops listing | 86 400 s, 24 h (question 4) |
| Feed reads in one drive | 5 rounds, one page from each due authority per round |
| `exchange.drive` starts no new work after | 20 s (replaced by D-EM-5: 3 s) |
| Feed page | 100 members or 512 KiB |
| Empty status rows kept | 30 days |
| Authorities in a policy | 1 to 8 (`members`), 0 to 8 (`open`) |
| Trusted authorities for one person | 16 |
| Exchanges for one person | 8 (today's `MAX_SOURCES`) |
| Friends | 0 to 4 |
| Results from one remote source in an answer | 10 |
| `max_hops` | setting, 0 to `MAX_HOPS`, default 1 |
| `MAX_HOPS` | 1 (question 17, changed after the plan review) |
| `MIN_FORWARD_MS`: least time left to forward | 200 ms |
| `visited` entries | at most 8 |
| `BASE_MS`: the budget of a source with `hops: 0` | 1 700 ms |
| `HOP_MS`: added to the budget for each hop | 700 ms |
| Forwarded searches per forwarding exchange | 60 a minute |
| Forwarding per verified caller | 10 a minute |
| Forwarded searches started by one exchange | 1 in each 2 seconds, across all callers |
| Forwarded wants kept per forwarding exchange | 1 000 |
| Standing wants read for one offering version | 500 |
| Notifications for one intent version | 50 |
| Notifications per exchange per receiver | 20 a day (question 11) |
| Offerings read for one want version | 500 |
| `inbox.notify` request | 80 KiB |
| `inbox` rows kept | 500, 30 days |
| Answer of `exchange.search` | 768 KiB (as `directory.browse` today) |
| Own page of a forwarding exchange | 352 KiB |
| One friend part in a forwarded answer | 96 KiB |
| Result envelopes the client verifies for one `find` | at most 70 (50 shown, 20 refused) |

### Storage, backup and schema

| Service | Collections |
| --- | --- |
| `membership` | `settings`, `members`, `credentials`, `revocations`, `moderation_decisions`, `status` (with empty rows and the `updated_at_secs` index), `readers` |
| `exchange`, server half | `settings`, `publications`, `search_index`, `thumbnails`, `publication_log`, `node_state` (also the forwarding time step, EM-37), `status_cache`, `authority_state`, `decisions`, `forwarded_wants`, `friend_sends`, `match_jobs`, `notify_queue`, `wire_slots` |
| `exchange`, client half | `sources`, `search_runs`, `runs`, `held_memberships`, `trusted_authorities`, `published_to` |
| `inbox` | `notifications`, `allowed`, `mutes`, `wire_slots` |

- Each service has its own `SCHEMA_VERSION`, starting at 1. `DIRECTORY_SCHEMA_VERSION` goes.
- `membership.export` carries its own collections. `exchange.export` carries its settings, publications, decisions and client-half lists. It does not carry the cache, the queues, the runs or `node_state`, which are rebuilt (EM-40).
- `inbox` is not backed up. A notification is a hint about public data, and the exchange holds the facts.

### Security notes

- **Who can make the exchange call out.** The drive (to its own policy's authorities, its friends and the `inbox` services of matched intents), a verified publisher (to its own policy's authorities only), a verified searcher (to its own friends only, rate-limited), and the person on their own node. A stranger never chooses a target.
- **A verified caller is not a trusted caller.** Anyone can make many keys. So per-caller limits are not enough for work that holds a node-wide resource. Forwarded searches hold a `call-all` slot, and a node has only 4 (fact 20). The exchange-wide limit of one forwarded search started in each 2 seconds keeps the other slots free for the drive and for other apps (EM-37).
- **No amplification from an anonymous caller.** An anonymous search reads the index and the cache. It makes no outbound call.
- **Roster privacy.** The changes feed lists every member, also members who publish nothing. Only exchanges on the authority's reader list may read it ([question 3](#open-questions)). `membership.status` reveals one member whose DID the caller already knows, as today.
- **Wants are public.** A want holds an approximate area only (`IN-5`). Its text is free, so the want editor warns the person not to type an address (backlog row "A want's `Named` area label is free text").
- **Forwarded search.** A friend sees the exchange that forwarded to it, not the client. The forwarding exchange sees the query, as a directory does today.
- **What `visited` tells.** It holds only the exchanges on this request's path. The client does not add its other exchanges, because that would tell every exchange which other exchanges the person uses.
- **`inbox`** is one new network-facing service on every node. It is bounded by the allow-list, a daily slot per exchange, a size cap, the mailbox's quotas, and the key dedupe.
- **`CallTarget::Service`** is not enforced by the host (fact 11). EM-3's three checks make the convention checkable: the source scan, the dependency check, and the test proxy that sees no call. The real fix is a manifest flag that lets the host refuse `CallTarget::Service` from a service without it (a backlog row).

### The Hub and `roymctl`

**Hub** (`crates/roym_web/ui/src/`):

- The Directory tab ([`screens/directory.ts`](../../../../crates/roym_web/ui/src/screens/directory.ts)) becomes **Exchanges**: the list of exchanges, a **Trusted authorities** list, and one search with the browse filter panel (today's one-source panel, in `shop/directory_browse.ts`). A result shows its source exchange and its status label.
- The SynOrg screen ([`screens/synorg.ts`](../../../../crates/roym_web/ui/src/screens/synorg.ts)) gets two parts. **Membership** holds the authority settings, the members and the credential panel ([`screens/synorg_members.ts`](../../../../crates/roym_web/ui/src/screens/synorg_members.ts)). The panel's "listing" field for a suspension goes ([`synorg_members.ts:202`](../../../../crates/roym_web/ui/src/screens/synorg_members.ts#L202)), because an authority no longer hides one intent (EM-15). **Exchange** holds the exchange settings, the publishing policy, the authorities, the friends, the publications and the hidden intents.
- A **Wants** screen: the person's wants, publish to exchanges, and for each want its bids side by side (`transaction.bids`), with Accept, Decline, Suggest changes and Close.
- A **Matches** list from `inbox.list`, refreshed on `inbox.match` events.
- Every file that calls `directory.*` today moves to the new names: `directory/search.ts`, `directory/membership.ts`, `screens/memberships.ts`, `screens/listings.ts`, `shop/browse_client.ts`, `images/read.ts`, `records/resolve.ts`, `shop/link_from_listing.ts`, `screens/backup.ts`, `session/enrolment.ts`.

**`roymctl`** ([`commands/roym/`](../../../../apps/roymctl/src/commands/roym)): `roym directory …` and `roym credential …` become `roym exchange …` (sources, find, publish, serve, publications, hide), `roym trust …` (trusted authorities), and `roym membership …` (serve, member, credential, revocation, status). `roym browse` calls `exchange.shop-call` and `exchange.browse-source`. The `--intent` flag of `member suspend` goes ([`directory.rs:407`](../../../../apps/roymctl/src/commands/roym/directory.rs#L407)); `roym exchange hide` takes its place.

**Every place the `directory` name appears** (found with `git grep` outside `crates/roym_directory`). F1a changes each one:

- **Manifest and WIT:** `roym.toml`; each service's WIT package (today `crates/roym_directory/wit/world.wit`, `syneroym-roym:directory/api@0.1.0`) and the interface constant in `services.rs`.
- **Rust lists and modules:** `services.rs` (`ALL`, `SIBLINGS`); `router.rs` and its tests; `roym_core::method::directory` and `roym_core::directory` (split, not only renamed); the root `Cargo.toml`; `crates/substrate/Cargo.toml` and its `roym` feature; `crates/substrate/src/runtime/roym.rs` (factories, owners, bindings); `test_constants.rs`; `roym_web`'s dev-dependencies; `method_contract/contract.rs`.
- **Tests:** the parity harness (`helpers.rs`, `native_wiring.rs`, `test_proxies.rs`, and `dual_build_parity/directory.rs`); the golden shapes `crates/roym_web/tests/method_shapes/directory_*.json`; the substrate test helpers (`common/roym.rs`, `common/roym_flow.rs`); the substrate tests `roym_app_e2e.rs`, `roym_browse_e2e.rs`, `roym_directory_e2e.rs`, `roym_want_e2e.rs`, `roym_restore_e2e.rs`, `roym_trust_e2e.rs`.
- **Hub:** `main.ts` and `navigation.test.ts` (the tab list), `enrolment.ts`, `backup.ts`, and the files in [The Hub and `roymctl`](#the-hub-and-roymctl).
- **`roymctl`:** `signing.rs`, `backup.rs`, `roym/browse.rs`, `roym/find.rs`, `roym/tests.rs`, and `roym/directory.rs`.
- **e2e and demo:** `node-boot.ts`, `global-setup.ts`, `tests/roym-hub.spec.ts`, `tests/roym-trust.spec.ts`, `demo/30-roym-client.sh`, `demo/30-roym-client.spec.ts` and `demo/70-roym-shop.spec.ts`.
- **xtask and tools:** the `xtask` sibling list; the entry for `dual_build_parity/directory.rs` in `xtask/oversized-test-files.txt`, which goes or changes when that file is split (ratchet rule); the `mise.toml` build loop.
- **Docs:** AGENTS.md.

A guard keeps it complete: F1a's EM-39 test also greps the repository for `services::DIRECTORY` and `roym:directory`.

### Differences from the overview and sibling changes

The Deviations section stays empty until building starts. These are the differences this design makes on purpose.

| Rule elsewhere | This design | Reason |
| --- | --- | --- |
| Overview, architecture: "the client half of `directory` keeps only the lists and calls the library" | The client half is part of `exchange`, and it searches with the same code as the exchange ([question 1](#open-questions)). | The overview also says that only `obligation` and `exchange` call other nodes. A separate client service would be a third. |
| Overview, "Membership and exchange": the authority signs decisions about a member, the exchange about an intent | Built as written. It changes today's code: an authority can no longer sign a decision of scope `intent`. | The overview's table. |
| Overview, notes: "the same-SynOrg case … with a cache time of 0" | One code path (the feed), woken on the same node by the `membership.status` event. | A cache time of 0 would put an authority call on every anonymous search. |
| Overview, "Federation": the exchange forwards each search to its friends | Only the first page of a verified caller's search is forwarded. An anonymous caller gets the friend list. | One anonymous request must not cause up to 4 outbound calls. Paging a merge of five indexes has no stable cursor. |
| Overview, `VX-34`: a friend never forwards a search on | The client chooses the hop count, and each exchange caps it with `max_hops` ([question 17](#open-questions)). `MAX_HOPS` is 1 in M08F, so the behaviour is the overview's. | Owner review, 2026-12-16: one search path for the client and the exchange. |
| Overview, "Federation": a timeout for each friend | Each request carries a budget. A source gives its remote sources its own budget minus `HOP_MS`. | One rule for any hop count. An exchange always answers before its caller stops waiting. |
| Intent matching, `IM-18`: a `match` event | The kind is `inbox.match`. | Every event kind has its service's prefix (`transaction.card`). |
| Intent matching, "`inbox` … calls no other service" | Kept. `exchange` pushes the allow-list to `inbox`. | `inbox` must check its caller without a call of its own. |
| Intents, `IN-6`, and the intents Deviations: a want stays on its node | Refusals 1 to 3 of `IN-6` go, and so do the three want refusals that M08D added (fact 24). Refusals 4 and 5 stay: no `shop.*` method returns a want, and `intent.list` lists offerings unless asked. The library still refuses a want hit for `kind: offer`. | M08F publishes wants. |
| Intents: the record's fields | Gains `inbox_address`, optional, on both kinds. | The exchange needs the routing id to notify. The owner's signature makes it the owner's consent. |
| Agreements: the enquiry's fields | `EnquiryPayload` gains `found_at`. | The quote author cannot know the home exchange otherwise. |
| Agreements: `home_exchange` and `answers.kind = "want"` refused in M08C | Accepted. | As the agreements change planned. |
| Shop: `directory.browse`; open foundation: `directory.search` and `SearchQuery` | One method, `exchange.search`, with the browse query and three new fields ([question 2](#open-questions)). | One query format for one shop, one exchange and many exchanges. |
| Open foundation: the library cuts each source to 10 results before it checks (fact 22) | The client merges first, then verifies only what enters the page: at most 70 envelopes. | With forwarding, a cut per source would always drop the friends' results. |
| Open foundation: `FIND_SOURCE_TIMEOUT_MS` | The time rule uses `BASE_MS + MAX_HOPS × HOP_MS` in its place (fact 21). | One rule for any hop count. |
| Membership and exchange: an authority hides one intent with scope `intent` (today's member panel and `roymctl`) | Only the exchange hides an intent. The member panel's listing field and `roymctl`'s `--intent` flag go. | EM-15. |
| Shop: `ThumbSource` value `"directory"` | `"exchange"`. The merged hit's `sources[].directory` becomes `sources[].source`. | No wire value names the old service (EM-39). |
| Shop: `BrowseOutput.issuers`, a map from issuer to evidence | `memberships`, a list of `{ member_did, issuer_did, evidence }`, one pair per member and authority. | A member can have pairs from several authorities (F1b). |
| Open foundation: `Source { did, pinned_issuer }` | `Source { address }` plus the person's trusted issuers. | The overview replaces the pinned issuer with the list of trusted authorities. |
| Requirements, `[DIR-SYN]` "Pinned Directory Sources" | Trusted authorities, apart from the list of exchanges. | Overview, "Client trust". |

### Rejected options

- **One service with role flags.** It keeps today's shared code paths between the member list and the index, and it gives the member list the right to call out. With two services, "an authority depends on nothing" is true because `membership` has no code that calls out.
- **The exchange reads `membership.status` once for each member.** One call per member per cache period does not scale. The overview asks for one feed per authority.
- **The authority pushes changes to each exchange.** The authority would need to know and call its exchanges. It would then depend on them.
- **A search reads stale membership status again.** A stranger's request would make the exchange call out.
- **The forwarding exchange verifies its friends' results.** The client verifies anyway (principle 3), and the measured cost of checking is high: 80 results with full evidence used about 73 % of a WASM call's instruction budget ([roym-open-foundation](../roym-open-foundation/change.md), Deviations).
- **Pinned issuers beside trusted authorities.** Two trust lists would disagree, and a person could not tell which one a label came from.
- **A bid count kept at the exchange.** The exchange holds no deal data (owner decision, 2026-11-20). See question 5.
- **Matching inside `exchange.publish`.** A publisher's call would wait for up to 500 wants and 50 calls. The drive does it.
- **Match notifications as Conversation messages.** A conversation needs first contact and pre-keys, and machine notices would mix with people's messages.
- **Backing up `inbox`.** Its rows are hints about public records. The exchange holds the facts.
- **The client's other exchanges in `visited`.** It would save duplicate work when two of the person's exchanges are friends. But it would tell every exchange which other exchanges the person uses. The merge removes the duplicates instead.
- **A fixed timeout for each level.** It needs a new number for each hop count, and a slow friend could hold back the exchange's own results until the client stopped waiting.

## Open questions

Each has options and a recommendation. Questions 5 to 8 and 15 are open in the [M08F task.md](../../milestones/M08F-discovery-and-matching/task.md) ("Open before planning") or in the overview. Questions 10 to 14 are open in [roym-intent-matching](../roym-intent-matching/change.md). Questions 17 to 19 come from the owner's review on 2026-12-16. The others are new.

1. **Where does the person's search client live?** (New.)
   - (a) In `exchange`, as its client half. Every node runs `exchange`; the server half is active only with settings.
   - (b) In a new service, for example `search`, beside `exchange` and `membership`.
   - (c) Keep a service named `directory` for the client half only.

   Recommendation: (a). The overview says that only `obligation` and `exchange` call other nodes; (b) and (c) add a third service that calls out, with its own review of the same risks. The client half and the forwarding exchange also share the federated query library and the outbound-call code. Today's `directory` already holds both halves without sharing a collection.

   **Decided 2026-12-16, owner:** (a). The owner adds: the client and the exchange are the same search code. The exchange's own index is its local source. The client's local source is empty until it holds saved data, such as favourite offerings. See [One search path](#one-search-path-for-the-client-and-the-exchange).

2. **One query format at the exchange?** (New.)
   - (a) One method, `exchange.search`, with the browse query. `SearchQuery` and `directory.search` go, and `exchange.find` runs the browse query.
   - (b) Keep both: `exchange.search` with `SearchQuery` for the federated search, and `exchange.browse` with the browse query.

   Recommendation: (a). The hard filters of `IM-3` are the browse query, so (b) would need the in-return check for two formats. One format also closes the backlog row about the library, and the Hub keeps one filter panel. The cost: the rename slice also moves `find` and the Hub search to the browse query.

   **Decided 2026-12-16, owner:** as recommended.

3. **Who may read an authority's changes feed?** (New.) The feed lists every member, also members who publish nothing.
   - (a) Any verified caller.
   - (b) Only exchanges on the authority's reader list, which its operator keeps. A same-node call is always allowed.
   - (c) A caller gets changes only for members it asked about before with `membership.status`.

   Recommendation: (b). (a) gives any stranger the whole roster. (c) needs state for each caller at the authority. A reader list is one more setting, and an authority still calls nobody.

   **Decided 2026-12-16, owner:** as recommended: (b).

4. **An authority that cannot be reached.** (New.) How long does an exchange keep listing a member on membership status it cannot read again?
   - (a) Until the credential's own expiry.
   - (b) For 24 hours after the last successful read, then not listed until a read succeeds.
   - (c) Not listed after the first failed read.

   Recommendation: (b). (a) hides a revocation for up to 2 years (`MAX_CREDENTIAL_LIFETIME_SECS`). (c) empties the exchange each time an authority's node restarts. The client's own check (EM-17) still shows what the authority says.

   **Decided 2026-12-16, owner:** as recommended.

5. **Does a want show how many bids it has?** (Overview, open question.)
   - (a) No.
   - (b) The wanter's node publishes a new signed want version with a count, labelled "stated by the wanter".
   - (c) The exchange counts bids.

   Recommendation: (a). The exchange cannot count: bids go through Conversation, and the exchange holds no deal data. (b) costs a publish and a matching job for each bid, and the count cannot be checked.

   **Decided 2026-12-16, owner:** as recommended.

6. **Can a wanter close a want without answering each bid?** (Overview, open question.)
   - (a) Yes. "Close" is one action. It withdraws the want everywhere and declines every open bid with a `deal-decline` of code `want-closed`, with no further action.
   - (b) Yes. "Close" withdraws the want. Open bids stay until their quotes expire.
   - (c) No. Each bid must be answered first.

   Recommendation: (a). It is one action (principle 13), and each bidder learns the result at once and can free its slot.

   **Decided 2026-12-16, owner:** as recommended.

7. **A bid to a wanter whose node is offline.** (New.) First contact needs one live `prekey-bundle` call (fact 18). Many wanters use phones.
   - (a) Keep today's behaviour. The bid waits in the bidder's outbox until both nodes are online once. The Hub says "waiting for the wanter's node". No new mechanism in M08F; the backlog row stays.
   - (b) Fix first contact in M08F: publish a signed prekey bundle in the service record (the backlog row's option).

   Recommendation: (a), the same answer as the obligations change's question 15. (b) is a Conversation change with its own security review, and it is not part of M08F's task list. If demo or test use shows bids failing often, (b) becomes its own change.

   **Decided 2026-12-16, owner:** (a) for M08F. The fix is a separate Conversation change, and the owner prefers a published prekey bundle for it. Every M08F call that may wait goes through the host's queued call, so a later mailbox mode needs no change in `exchange` or `inbox` ([Matching at the exchange](#matching-at-the-exchange), "Sending").

8. **Friend timeout, cap per friend and number of friends.** (Overview, open question.)
   - (a) A timeout of 700 ms for each friend, 10 results per friend, at most 4 friends.
   - (b) Larger values, with a longer client timeout for an exchange that has friends.

   Recommendation: (a). The client gives each exchange 1 700 ms (fact 10), so the exchange must have its friends' answers in well under that. 4 friends at 10 results each, plus the exchange's own 10, is 50 results: the size of today's merged page. The F5 plan measures the client's checking time for 8 exchanges, each with 4 friends, before it fixes these numbers.

   **Decided 2026-12-16, owner:** 10 results from each friend and at most 4 friends. The fixed friend timeout is replaced by the budget that each request carries: a source gives its friends its own budget minus `HOP_MS` ([One search path](#one-search-path-for-the-client-and-the-exchange)). After the plan review, the guard on the client's checking cost is the bound of EM-19 (at most 70 envelopes), not only a measurement in F5.

9. **Does a friend show a forwarded want to its own offerers?** (New.) `IM-12` says a friend keeps a forwarded want as a standing want and sends matches back.
   - (a) No. It uses the want only to match. It does not list it in its own want search, and it does not notify its own offerers who opted in. Its publishing policy then does not apply.
   - (b) Yes. It treats the want as published to it, so its publishing policy applies, and the want can be refused.

   Recommendation: (a). It does what `IM-12` asks and nothing more. Under (b), a friend whose policy is `members` would refuse most forwarded wants, and an exchange would publish wants that its own members never chose to send there.

   **Decided 2026-12-16, owner:** (a), with a want-reach policy hook (EM-42). M08F ships the default policy only. Later policies, for example "this exchange's offerers first, then other exchanges while the want is still open", get a backlog row.

10. **Offerer notifications: on or off by default?** (Intent matching, open question.)
    - (a) Off. An offering opts in by carrying `inbox_address` under its owner's signature. Turning it off is a new version without it, or a mute (EM-32).
    - (b) On for every offering, with a per-offering switch.

    Recommendation: (a), as the matching change recommends. The signed field is the consent, so nobody else can opt an owner in.

    **Decided 2026-12-16, owner:** as recommended.

11. **Rate limit for match notifications.** (Intent matching, open question.)
    Recommendation: 20 a day for one exchange and one receiver, as the matching change suggests, counted at the receiver's `inbox` and also at the sending exchange.

    **Decided 2026-12-16, owner:** as recommended.

12. **Offerings open only to members (`open_to = members`).** (Intent matching, open question.) Recommendation: the exchange checks the wanter's cached membership status when the wanter holds a valid credential from a policy authority. Otherwise the pair passes, and the wanter's node checks before it sends a bid or an enquiry. This is the matching change's recommendation in the new terms.

    **Decided 2026-12-16, owner:** as recommended, for now. Reaching non-members later goes through the want-reach policy (EM-42).

13. **The time filter (`IM-21`).** (Intent matching, deviation.) The intent record has no validity or expiry field.
    - (a) Drop the offering side of the time rule. A pair is checked against the offering's status and the want's close time only. The offerer's node checks slots when it writes a bid or a quote.
    - (b) Add a validity field to the intent record.

    Recommendation: (a). An offering already leaves the index when it is withdrawn, and a field that the owner must keep up to date would be wrong most of the time.

    **Decided 2026-12-16, owner:** as recommended.

14. **Is one matching category enough (`IM-3`)?** (Intent matching, deviation.) A want carries 1 to 8 categories.
    Recommendation: yes. A pair matches when one of the offering's categories is one of the want's categories or under it. Requiring all would make a want with several categories match almost nothing.

    **Decided 2026-12-16, owner:** as recommended.

15. **Showcase and fuel.** (M08F task.md and overview.) May an exchange show a collage of offerings, with paid slots paid in **fuel**, a balance held at one exchange for that exchange's services only?
    - (a) Not in M08F. The backlog row stays, with the checklist of the task.md as its rules.
    - (b) A showcase with no fuel in M08F: the operator chooses entries by hand. They are labelled as the operator's choice and kept apart from search results and matches.
    - (c) Showcase and fuel in M08F, with fuel granted by hand by the operator.

    Recommendation: (a). M08F is already the largest sub-milestone of M8 by slice count. Fuel is a balance with a ledger, and it must not become a second currency by accident, so it deserves its own change document. If the owner wants a first step now, (b) adds one setting and one list, and it never changes match results or their order.

    **Decided 2026-12-16, owner:** as recommended: (a).

16. **When a person adds an exchange, does the Hub offer its authorities for the trust list?** (New.)
    - (a) Yes. The Hub shows the authorities that `exchange.info` names, each with its own box, not ticked.
    - (b) Yes, ticked.
    - (c) No. The person adds authorities only on the Trusted authorities list.

    Recommendation: (a). It costs the person one tick for the common case, and Roym still ships no default trust (principle 1). (b) would make adding an exchange mean trusting its authorities.

    **Decided 2026-12-16, owner:** as recommended.

17. **How far may a search travel, and who chooses?** (New, owner review 2026-12-16.) The overview allows one hop (`VX-34`).
    - (a) Keep the overview's rule: always one hop.
    - (b) The client chooses `hops` for each search, from 1 to `MAX_HOPS`, default 1. Each exchange caps it with its own `max_hops` setting. The budget grows with the hop count (`BASE_MS + hops * HOP_MS`), and each hop takes one from the count. `MAX_HOPS` is 2 in M08F.
    - (c) As (b), with no fixed upper limit.

    Recommendation: (b). The code is the same for any hop count, so a later raise changes one constant. A fixed limit is still needed, because each hop multiplies the work: with 8 exchanges and 4 friends each, one hop makes up to 32 friend calls, and a second hop up to 128 more. Each hop also adds results that the client must check within its instruction budget, and 700 ms to the wait. F5 measures fuel and time with 2 hops. If 2 does not fit, `MAX_HOPS` stays 1, and the overview's rule holds unchanged.

    **Decided 2026-12-16, owner:** as recommended: (b), with `MAX_HOPS` 2.

    **Changed 2026-12-16, owner, after the plan review:** `MAX_HOPS` is 1 in M08F. With 2, the largest budget breaks the 5 s dispatch limit (fact 21), and the client's checking cost grows about 4 times. `hops`, `visited` and the time budget rule stay, so a later change raises one constant. The client chooses `hops` 0 or 1. A backlog row, "Forward searches more than one hop", holds the conditions for a raise: the EM-19 bound, room in the dispatch limit, and the per-part cap of [The merge](#one-search-path-for-the-client-and-the-exchange).

18. **Several admins for one SynOrg?** (New, owner review 2026-12-16.) Today one owner runs each SynOrg. The owner issues credentials, sets the publishing policy and hides intents. Members have no admin rights. A cooperative often has a managing committee instead. The requirements list multi-signature voting as not built yet.
    - (a) Not in M08F. One owner for each SynOrg, as today. Several admins become their own change, with a backlog row.
    - (b) Admins as delegates. The owner gives each admin a delegated signing key. A delegation certificate has a lifetime and a scope, and the owner can revoke it ([ADR-0001](../../../decisions/0001-delegation-certificate-format.md), [ADR-0024](../../../decisions/0024-client-gateway-identity-and-auth-service.md)). Records are signed in the SynOrg's name, and a verifier already accepts a delegated key that chains to the issuer ([`membership.rs:300`](../../../../crates/roym_core/src/membership.rs#L300)). So verifiers change nothing. Each record names the key that signed it, so the SynOrg can see which admin acted. There is no voting.
    - (c) A real committee: several signatures for one decision, or voting. Every verifier changes.

    Recommendation: (a) in M08F, and (b) as the next step in its own small change. (b) reuses delegation, but it still needs a screen to name and remove admins, and a check that a delegated key can be limited to SynOrg records. Those are SynOrg features, not exchange features, and M08F is already the largest sub-milestone. (c) is a much larger trust change.

    **Decided 2026-12-16, owner:** as recommended: (a) in M08F. Admins as delegates get their own change and a backlog row.

19. **Call "standing" "membership status"?** (New, owner review 2026-12-16.) In English, "standing" can sound like reputation. Here it means only whether a membership is valid now.
    - (a) Rename in M08F, because F1a renames every method anyway: `membership.status`, `exchange.check-status`, the `membership.status` event, and the term "membership status" in the Hub and the docs. The code type `MembershipEvidence` keeps its name.
    - (b) Keep "standing".

    Recommendation: (a). The rename costs almost nothing extra in F1a, and a plain word helps every reader.

    **Decided 2026-12-16, owner:** as recommended: (a). This document uses the new names.

## Tasks

[M08F task.md](../../milestones/M08F-discovery-and-matching/task.md) holds a first list of the slices (F0 to F5). This list maps the work onto them. It proposes to split F1 in two, because the rename alone touches almost every file listed in [The Hub and `roymctl`](#the-hub-and-roymctl). The milestone start refreshes task.md and decides.

- [x] **F0:** this document reviewed (T2); every open question decided.
- [x] **F1a, split and rename.** `membership`, `exchange` and `inbox` (an empty shell) replace `directory`. The authority settings and the exchange settings. One query method with the browse query ([question 2](#open-questions)), and the library moved to it. The client half with trusted authorities in place of pinned issuers. The library takes a local source and remote sources, merges first and verifies only what enters the page. Same-node behaviour as today: the exchange's policy names its own authority. The `status_cache` and `authority_state` collections, the feed read on the drive and the full read, for the node's own authority only, woken by the `membership.status` event. In F1a, `membership.changes` admits only `Caller::Internal`. The publish-time read for the own authority (D-EM-2) and `exchange.check-status` (D-EM-3). The Hub and `roymctl` renames. Backup split. Built in two PRs (the F1a plan, Q1); all three parts are built, including the `directory` to `exchange` rename, the `inbox` shell, the guards, story 90 and the close-out. (EM-1 to EM-8 (EM-7 for the same-node caller only), EM-9 for the own authority, EM-10, EM-12, EM-13 for the own authority, EM-15, EM-16, EM-17, EM-18, EM-19, EM-39, EM-40; demo story 90.)
- [x] **F1b, membership status across SynOrgs.** The publishing policy with authorities of other SynOrgs, the feed reads and full reads of authorities on other nodes, the publish-time read, an unreachable authority, the reader list. (EM-9 to EM-11, EM-13 for authorities on other nodes, EM-14; VX-30 to VX-32.) `exchange.check-status` moved to F1a (D-EM-3).
- [x] **F2, wants and bids.** Wants published and found, the three `IN-6` refusals removed, `answers.kind = "want"`, the wanter's checks, `transaction.bids`, closing a want, `found_at` and `home_exchange`, `published_to`, the want display hook point (`ML-26`), the Wants screen. (EM-21 to EM-28; VX-3, VX-4, VX-6, AG-3; demo story 91.)
- [x] **F3, hard filters and relevance.** The four query fields (`include_unpriced`, `include_remote`, `in_return`, `categories`), the in-return check, the budget and area rules, the ranked text read in the data layer, relevance, personal ranking on the node, the per-caller slot on every verified wire call to `exchange`. Built 2026-12-20 with `query-ranked` in WIT/`data_db` and every host, the shared browse clauses and evaluator, `matching::pair`/`query_for_want`, `exchange.find-for-want`, `transaction.counterparties`, `roymctl` filters, the Hub controls, story 93 and the close-out. (EM-20; IM-3 to IM-8, IM-19 to IM-21.)
- [x] **F4, matching and notifications.** Standing wants are the want rows of the search index; `match_jobs`, `notify_queue`, the `inbox` service in full, `inbox_address`, mutes, rate limits, the `inbox.match` event, the Hub Matches tab with its badge and First matches, the `notify` editor boxes, `roymctl roym inbox` and `--published-only` find, the allow-list push, the drive's new steps, the want-reach default policy, substrate tests T29 and T30, story 94 and the close-out. Built 2026-12-21 to 2026-12-22. (EM-29 to EM-32, EM-42; IM-9 to IM-11, IM-14 to IM-18.)
- [x] **F5, friend exchanges and close-out.** Friends, forwarded search with `hops`, `budget_ms` and `visited`, forwarded wants and matches, the forwarding limits (also the exchange-wide one), the answer size rule, the measurement of the own-search time on the WASM build. Close-out. (EM-33 to EM-38; VX-33 to VX-36, IM-12, IM-13.)

Rows in [deferred-backlog.md](../../deferred-backlog.md) that M08F closes or touches (by title): "`$search` returns rows in id order" (F3); "The federated query library runs only `directory.search`" (F1a); "the browse query has no `include_unpriced` or `include_remote`" (F3); "A directory or aggregator does not query other directories" (F5; its code links are stale); "No reader yet for the want display translation hook point" (F2); "A want's `Named` area label is free text" (F2); "the `shop.*` methods and `directory.browse` have no per-caller rate limit" (F3, for `exchange.search`); "A guest cannot read the `call-all` limits" (F5); "Exchange showcase and fuel" (question 15); "The receiver of a commitment cannot own its reservation" (stays: not needed, see Scope). Rows added with this document: "Forward searches more than one hop" (question 17) and "The host does not enforce which services call other nodes" (EM-3). New rows at close-out: want-reach policies other than the default (question 9); a client local source of saved offerings (question 1); several admins for one SynOrg (question 18).

## Decisions

The owner's answers to the open questions are recorded under each question, as **Decided**. Decisions made while building go here, as `D-EM-1`, `D-EM-2` and so on.

These four come from the owner's answers to the F1a plan's questions on 2026-12-16 ([slice-f1a-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f1a-implementation-plan.md), section 2.1, Q2 to Q5).

- **D-EM-1. The exchange reads its own node's authority by a sibling call.** `exchange` declares `depends_on = ["catalog", "membership"]`. It calls `membership.changes` and `membership.status` on its own node with `CallTarget::Dependency("membership")`, which arrives as `Caller::Internal`. The feed-read function takes the call target, so F1b passes `CallTarget::Service(address)` for an authority on another node. This changes the `depends_on` cell of `exchange` in [Services after the split](#services-after-the-split) and the same-node note in [The status cache](#the-status-cache). `membership` still depends on nothing. Reason: no test proves that a `CallTarget::Service` call to a service on the same node arrives as `Internal` in both builds, and a sibling call is how every other same-node call in Roym works.
- **D-EM-2. F1a reads a missing status row at publish time for the own authority.** In mode `members`, when the publisher's cached row is missing or has empty evidence, or when the own authority's last successful feed read is absent or older than `status_cache_secs`, `exchange.publish` reads it first with one sibling call to `membership.status`. It uses the authority's feed time, not the row's own `read_at_secs`, because the change feed omits an unchanged member. An empty answer is not stored. F1b extends the same code to authorities on other nodes with one `call-all` (the rest of EM-13). `exchange.search` still never calls an authority. Reason: without it, a member who gets a credential and publishes at once is refused until the drive runs, which is not today's behaviour.
- **D-EM-3. F1a builds EM-17.** `exchange.check-status { issuer_did, member_did }` calls the trusted authority's `membership.status` in F1a, not F1b. Reason: EM-16 removes the pinned issuer in F1a, and today's `check-standing` has no issuer to judge with after that.
- **D-EM-4. The browse query does not take over `open_to` and `extension`.** `SearchQuery` had both filters, and no Hub or `roymctl` caller sent them. Removing `directory.search` (question 2) removes them. F3 can add `open_to` with the hard filters (question 12). A backlog row records the loss.

These three come from the F1a plan review, round 1 ([slice-f1a-review.md](../../milestones/M08F-discovery-and-matching/slice-f1a-review.md), P1, P2 and P4). Each one corrects a number or rule of this design that could not work as written.

- **D-EM-5. The drive is bounded by the guest's time limit.** A WASM guest call stops after `dispatch_epoch_timeout_secs`, 5 s by default (fact 21), and a wake's call limit (fact 16) does not extend it. So `exchange.drive` starts no new work after 3 s of its own time, checks the time after each member, and saves its cursor after each page and when it stops. The wake's `timeout_ms` is 5 000. The 5-round limit stays. `exchange.import` runs one bounded drive, not a whole full read. This changes "starts no new work after 20 s" in [The drive's order and time](#the-status-cache) and in the limits table. The later drive work (withdrawals, match jobs, notifications, forwarded wants) shares the same 3 s; F2 to F5 plan within it, or split the work across drives.
- **D-EM-6. The feed cursor restarts at the pass start.** A pass is the pages from a start until a page has no `next`. When a pass ends, the reader's next pass starts at `answered_at_secs` of the pass's first page minus 60 s, not at its last seen `updated_at_secs` minus 60 s. Every write made during the pass has an `updated_at_secs` at or after that time, so a member written in the cursor's own second with a smaller DID is not missed when a pass spans several drives. On `reload`, or with no reader state, the change cursor starts at that page's `answered_at_secs` minus 60 s and a full read runs beside it. The full read deletes only the cache rows it did not return and that were last read before it started. Because passes overlap, a member whose evidence did not change is not written again. A status write with unchanged evidence keeps its `updated_at_secs` at the authority too.
- **D-EM-7. The client's pair checks have a cap.** For one result the client verifies at most 2 pairs from trusted issuers, each once for the page, and stops at the first valid one. One `find` verifies at most 70 pairs. A result past the cap gets the verdict `Unknown { reason: "check-limit" }`. So a page of hostile pairs costs at most 70 evidence checks and 70 envelope checks, below the 80 full checks measured in fact 22. With two pairs per member in F1b, an honest page still stops at the first valid pair.
- **D-EM-8. `trust.add` is bound to the DID the person confirmed.** `trust.add { address, issuer_did }` asks the authority's `membership.info` and refuses with `-32602` and `data.code = "issuer-mismatch"` when the answer names another DID. A row is keyed by `issuer_did`; adding an issuer already trusted at another address is refused with `data.code = "issuer-already-trusted"` (the person removes the old row first). The Hub does not offer an issuer already on the trusted list; it shows the authority's full DID and sends address and DID with the tick. Reason: without binding the confirmation, a second answer or another exchange could change the stored address or DID, and `check-status` would ask the wrong party.

These four come from the owner's answers to the F1b plan's questions on 2026-12-17 ([slice-f1b-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f1b-implementation-plan.md), section 2.1, Q1 to Q4), each as recommended.

- **D-EM-9. An authority is stale as a whole, not per row.** An authority is stale when the exchange has an `authority_state` row for it and its feed has not answered for more than `STATUS_STALE_SECS` (86 400). The time counts from `last_ok_secs`, or from `first_seen_secs` (the first try) when the feed never answered. The stale limit is `max(STATUS_STALE_SECS, 2 × status_cache_secs)`, so a `status_cache_secs` near 24 hours does not make an authority stale just before each read. A stale authority gives no listed window, no `memberships` pair in a search answer, and no admission: a publish gets `Unknown { reason: "authority-stale" }` for it, with no publish-time read. Other authorities in the policy are not affected. When an authority becomes stale or answers again, the drive starts the window rewrite of every index row. This replaces the per-row rule in EM-14's text. Reason: the change feed omits unchanged members, so a per-row rule unlists every stable member for part of each day (F1a review R16).
- **D-EM-10. Remote authorities are added through `exchange.set-settings`.** There is no `exchange.add-authority` or `exchange.remove-authority`. `set-settings` accepts authorities on other nodes. For each remote authority that is new or changed since the stored settings, it calls `membership.info` at the address, all in one batch, and refuses the whole save with `-32602` and `data.code = "issuer-mismatch"` (the answer names another issuer or none) or `"authority-unreachable"` (no answer; `data.reason` names `unreachable`, `busy` or `too-many`). A policy that names one issuer twice is refused with `data.code = "duplicate-authority"`. The own authority keeps the sibling check, with `data.code = "not-own-authority"`. This changes the method list in [Exchange settings and the publishing policy](#exchange-settings-and-the-publishing-policy). Reason: the policy is one value, the Hub already sends it whole, and `set-settings` already starts the window rewrite when it changes.
- **D-EM-11. EM-11 is proved without a "read now" method.** A parity test sets the authority's state back in the store and calls the drive by hand, with 500 changed members. A substrate test on two real nodes uses `status_cache_secs` 60 and the real wake, and waits at most 150 s for a revocation to show. Reason: it tests EM-11 as written, with the real wake, and adds no method that exists only for a test.
- **D-EM-12. Demo story 92 shows an exchange that accepts another node's guild.** `92-roym-cross-synorg.spec.ts` runs after story 90 on the same nodes. Alice's guild, with category `cooking`, adds Bob's exchange as a reader; Bob adds Alice's guild to his policy; Alice publishes a cooking class; Bob trusts Alice's guild and finds it marked valid. It has no revocation step, which would need a 2-minute wait. Story 90 is not changed.

Written while building F2 (2026-12-19). The owner had not answered the F2 plan's questions Q1 to Q7; the build followed the plan's recommendations and records them here. The owner confirmed D-EM-13 to D-EM-19 as written on 2026-12-20, D-EM-19 (one pull request) included.

- **D-EM-13. `transaction.bids` lists one row per deal (quote id), not per bidder (F2 plan Q1 (a)).** One bidder may send two quotes with different quote ids; both rows appear. Story 91 uses one bidder with two offers, while a three-node substrate test uses two bidders. EM-24's text changes from "from each bidder" to "of each deal".
- **D-EM-14. `transaction` reads the node's own exchange through a sibling call (F2 plan Q2 (a)).** `transaction` gains `exchange` in `depends_on` and calls `exchange.published-to { intent_id }` to decide whether an enquiry's `found_at` becomes the quote's `home_exchange`. The call covers an instant as-listed acceptance written with no Hub open.
- **D-EM-15. Closing a want records one `transaction.want-closed` event (F2 plan Q3 (a)).** `transaction.close-want` records the event after it saves the withdrawn version, and `exchange`'s wake includes it. An online exchange sends the withdrawal within a few seconds instead of waiting for its 60 s drive.
- **D-EM-16. The wanter's node shows a notice for a mismatched `home_exchange` instead of refusing the bid (F2 plan Q4 (a)).** `transaction.bids` adds `home-exchange-not-published` when `home_exchange` is absent or is not an address in the want's `published_to`. The bid is kept, and the Hub shows the notice before Accept.
- **D-EM-17. An exchange keeps a withdrawal mark for the retention time (F2 plan Q5 (a)).** `exchange.publish` writes the mark only when the exchange already held a publication for that intent. `check_not_stale` treats the mark like a stored publication until `retention_secs` passes.
- **D-EM-18. The Hub's want editor has every want field except `required_attributes` (F2 plan Q6 (a)).** The attribute picker stays with the offering editor and arrives with the hard filters (F3). A backlog row records the gap.
- **D-EM-19. F2 is built in one branch and one pull request (F2 plan Q7 (b) rather than (a)).** The Hub screens in stage 2 read the wire fields and methods stage 1 adds, and the branch is already one reviewable change. Story 91 and the close-out are in the same PR.


These five come from the owner's answers to the F3 plan's questions on 2026-12-20 ([slice-f3-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f3-implementation-plan.md), section 2.1, Q1, Q2, Q5, Q7 and Q8), with the fixes of the plan review.

- **D-EM-20. The data layer gets a ranked text read as a new function, `query-ranked` (F3 plan Q1 (a)).** It takes a collection and options holding one filter with exactly one `$search` term and a limit (at most 1 000), and returns records in text-score order with a score that is higher when the match is better and comparable only inside one answer. It has no cursor. Every host implements it with the same ABAC after-step and field masking as `query`, and a short ranked page means fewer rows with no cursor to continue. Only the test component `data-layer-test` changes to call it.
- **D-EM-21. The browse query gains `categories` beside `category` (F3 plan Q2 (a)).** `categories` holds 1 to 8 category codes; any one matches, and a group matches its children. `check()` refuses `categories` with `category` (`categories`), or empty or more than 8 codes. No category facet is computed when `categories` is set, and `Skip::Category` skips `categories` too. EM-20's optional fields are therefore four in F3.
- **D-EM-22. Every verified wire call to `exchange` counts in a per-caller slot of 600 an hour (F3 plan Q5).** The salt, slot and counter code moves to `roym_core::wire_slot` and `obligation` calls it with its own limit of 60. `exchange` keeps the salt and counters in `wire_slots`. A refusal is `-32602` with message `rate-limited` and no `data`, as `obligation` answers. The Hub and `roymctl` say that the exchange is busy. `shop.*` stays without a slot. The drive prune examines at most 200 rows per drive for `exchange` (500 for `obligation`), continuing from the last examined row on the next drive. A forwarding friend exchange in F5 must count forwarded calls apart from its own caller slots.
- **D-EM-23. The Hub's F3 controls stay to the shared filter panel, a sort menu, Find offerings and the want editor's attribute picker (F3 plan Q7 (a)).** No area input is added to the Exchanges search. **Find offerings** sends the want's category, area, budget and gives to every exchange the person uses; the Hub shows a notice that says so. The Hub and `roymctl` also say when a search was cut at the read limit (more results exist; narrow the search). With no text, relevance keeps today's first-200-by-id read and reports `truncated.results`. An area input and a deeper personal search are backlog rows.
- **D-EM-24. F3 is built in one pull request (F3 plan Q8 (a)).** It has four stages, each built and checked with `mise run verify` before the next. Stage 1 is the ranked text read in the WIT, `data_db`, the hosts and `data-layer-test`, tested through `data_db`, the WASM sandbox host and the native host.

These six come from the owner's answers to the F4 plan's questions on 2026-12-21 ([slice-f4-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f4-implementation-plan.md), section 2.1, Q1 to Q6), with the fixes of the plan review (P1 to P19).

- **D-EM-25. The first matches after publishing a want come from the client, not the publish answer (F4 plan Q1 (a), P5, P20).** `exchange.publish` keeps its answer. Right after a publish succeeds, the Hub calls `exchange.find-for-want { intent_id, published_only: true }`; with `published_only` the sources are the want's live `published_to` exchanges only, and none gives `not-published`. A same-version replay of `exchange.publish` queues no job. A `done` or stopped `sent` notification row is kept for the inbox's memory time (`keep_until_secs`: the want's close time or 30 days after queueing, whichever is earlier), or until the intent is withdrawn or its `inbox_address` changes: a new want version does not send an old match again, and an old want does not lose its sent-match memory after 7 days while the inbox still remembers it for 30. `retry_until_secs` (7 days at most) bounds sending only. Only pending work (`queued` and unstopped `sent`) counts toward the 5 000-row cap; finished memory rows have their own 50 000-row cap and the oldest are evicted first, counted in `notifications_evicted` (P25). This is the IM-9 deviation.
- **D-EM-26. The exchange stops on any final refusal, for 24 hours, and checks size before sending (F4 plan Q2 (a), P8, P23).** `Rejected` stops sends for that receiver and intent version for 24 hours; a new version starts again. A shared `MAX_NOTIFY_FRAME_BYTES` below the 64 KiB mailbox seal is measured after JSON escaping; the exchange drops an oversized row without sending it and counts `notifications_oversize`. The inbox's `too-large` uses the same constant. A stop written from a mailbox receipt can come late or never, and a backlog row records that (the refusal word stays unread, Q2 (b) waits). A record of about 40 KiB or more is therefore not notified, and a backlog row records that.
- **D-EM-27. The inbox daily limit keeps `rate-limited` and retries later; both day keys start with `day:` (F4 plan Q3 (a), P1, P6, P20, P21).** The exchange and inbox counters use `day:notify:<inbox_address>|<own_issuer>` and `day:caller:<caller DID or internal>`; the inbox prunes old counters on write. When the exchange's limit refuses a row, the row gets `not_before_secs` at the next day's start and counts `daily_limited` once per row per day, so it does not block rows for another receiver. `has_work` counts only due queued rows, sent rows are polled oldest-`last_polled_secs` first and never reserve feed time or set `again`, and a new want version does not re-send an old match. A `Rejected` row writes its stop and stays as a stopped `sent` row until `keep_until_secs`; it is not polled again.
- **D-EM-28. A want carries `inbox_address` by default, with the owner consent check (F4 plan Q4 (a), P2, Q2).** `intent.set` has `notify: bool?`: absent on a new want is on, absent on a new offering is off; absent on an update keeps the prior version's state. When on, `catalog` calls sibling `inbox.address`; failure is `inbox-unavailable`. The notification carries `own_issuer` from the exchange's verified index row, never from the request; the inbox compares it with `signing::owner_did` and refuses `not-yours` before any slot; the exchange keys its day counter by `(inbox_address, own_issuer)`. `inbox.notify` also carries `valid_until_secs`, the earlier of the want's close time and 7 days, because `retry_until_secs` does not set the mailbox deposit time-to-live; the inbox refuses `expired` after it and `inbox.list` hides it. The notify check order is caller, owner issuer, size, repeat, expiry, mute, verify, then day slot just before the write (P3, P9).
- **D-EM-29. The Hub shows matches in a lazy Matches tab (F4 plan Q5 (a), P12, P14).** The tab shows the unseen count and list, mark seen, mute and unmute, hides matches of a closed or withdrawn own want, and resolves the own title with `intent.get`. The badge's size cost is in plan section 7.4. A notification carries no membership label; showing "in good standing" is out of scope.
- **D-EM-30. F4 is built in one branch and one pull request with four stages (F4 plan Q6 (a)).** P1 to P8 are fixed inside the plan steps, with their queue, send and matching parts in stage 3; they are not deferred to a later change.

These two come from the owner's answers to the F5 plan's questions on 2026-12-24 ([slice-f5-implementation-plan.md](../../milestones/M08F-discovery-and-matching/slice-f5-implementation-plan.md), section 2.1, Q1 and Q4). The answers to Q2 and Q3 change IM-12, so they are in the [intent matching change doc](../roym-intent-matching/change.md#deviations).

- **D-EM-31. A friend exchange gets 1.0 to 1.5 s, and an exchange starts at most one forwarded search in each 2 seconds (F5 plan Q1 (b)).** `BASE_MS` is 1 700 (first value 1 000), `HOP_MS` stays 700, and `DISPATCH_HEADROOM_MS` is 2 300 (today 3 000). The rule still holds: 1 700 + 700 + 250 + 2 300 = 4 950 ms, under the 5 000 ms limit. Measured on 2026-12-24 on the release WASM build: an own search over 200 offerings with 8 authorities takes 0.21 s, and the client's check of one full page takes 0.10 s. The gap is 2 seconds, not 1, because a forwarded search can hold a `call-all` slot for up to 1.75 s; so forwarding uses at most 2 of the node's 4 slots. A second search in the same 2 seconds gets the exchange's own results, and its friends are named `rate-limited`. F5 measures the worst case again with full friend parts, and asks the owner if the check takes more than 1 150 ms.
- **D-EM-32. F5 is built in one branch and one pull request with four stages (F5 plan Q4 (a)).** The stages are: forwarded search; the search in the Hub and `roymctl`; forwarded wants and matches; the end-to-end tests, the demo and the close-out. `mise run verify` passes at the end of each stage.

## Deviations

- **D-F1a-2 / D-EM-7, library labels and bounds.** `roym_core::membership` splits `evaluate` into `verify_evidence` and `judge`, and `MembershipLabel` (`verdict`, `unknown-authority`, `no-credential`) plus `MembershipPair` live in `membership/label.rs`. Each verdict label carries the `issuer_did` that judged it, including non-valid verdicts, so the person can check again with that authority. The library verifies only trusted pairs, once per pair per source page, never sharing one source's verified evidence with another, at most 2 trusted pairs per member and 70 pairs per find; past the cap the label is `Unknown { reason: "check-limit" }`. `BrowseOutput.issuers` is now `memberships: Vec<MembershipPair>`, and a merged hit's `sources[].directory` is `sources[].source`; `ThumbSource::Exchange` serializes as `"exchange"` (part 3). The client find parses every source first, merges round robin with the local part first and keeps each source page's own order (and its own sort), then tries each candidate's copies newest claimed first: a copy becomes the winner only when its verified `intent_id`, `record_id` and `issued_at_secs` equal its row's claims; a failed copy is refused for its own source only and the next copy is tried, every try counting against the budget. After a winner, a later copy with the same envelope bytes is listed without another check; any other later copy is verified within the same budget and listed only when its claims match, otherwise refused for its own source; unchecked copies past the budget are left out of the hit. `versions_differ` comes only from listed copies. It shows at most 50 and refuses at most 20, with at most 70 envelope checks, and no per-source cap of 10 (the plan's T4 and B5 say a source with more than 10 results is no longer cut to 10).
- **D-EM-3, `check-status` in F1a.** The old `directory.check-standing { source, member_did }` becomes `exchange.check-status { issuer_did, member_did }`, looks the issuer up in the person's trusted authorities, and calls the authority's status method directly. `exchange.memberships` rows and `held_memberships` are keyed by `issuer_did|member_did`. A search's held copy never replaces a row written by `check-status` at the trusted authority's own address, nor a newer row.
- **D-EM-4, no `open_to` or `extension` filter.** `SearchQuery` and the two filters are gone with `directory.search`; the browse query did not gain them.
- **A find takes one category.** `exchange.find` takes `{ query: BrowseQuery }`: one `category` (and its subtree), `page.size` instead of `limit` clamped to 50, and the browse query's `area`. A `page.cursor` is refused with `-32602` and `data.code = "cursor-not-supported"`.
- **Trusted authorities.** `trust.list`, `trust.add { address, issuer_did }`, and `trust.remove { issuer_did }` are local owner methods routed under `trust.`, with D-EM-8's `issuer-mismatch` and `issuer-already-trusted` refusals. Rows are keyed by `issuer_did`, hold `{ issuer_did, address, name }`, and are capped at 16. Sources have no `issuer_did`, and `exchange.add-source` refuses an `issuer_did` field with `-32602`. The exchange schema version is 11 (the membership authority has its own schema version 1) and the backup carries a `trusted_authorities` section.

- **Part 2 split and F1a edges.** `exchange` depends on `membership` and calls `membership.status` and `membership.changes` with `CallTarget::Dependency("membership")` (D-EM-1). `membership.changes` refuses any non-internal caller with `-32013` before parsing its params (`admit::require_internal_method` in `crates/roym_membership/src/app.rs`). In F1a the exchange reads only its own authority: `exchange.set-settings` checks every listed authority's `address` and `issuer_did` against the sibling `membership.info`, and answers `-32602` with `data.code = "authority-not-supported"` for any other listed authority. `policy` is required, `policy.mode` is required inside it, and an authority label is at most 64 bytes; unknown fields in another node's `info` answer and its policy are ignored for forward compatibility. `status_cache_secs` defaults to 900 and `friends` to empty.
- **Publish-time read and refusal.** After the rate limit and publication log, `exchange.publish` admits under the policy. In `members` mode a missing or stale own-authority status is read with one sibling `membership.status`; an empty answer is not cached, so a refused publish writes no `status_cache` row and still spends one publication limit unit. In `open` mode admission returns before the authority loop, so an open publish makes no `membership.status` call and writes no cache or authority state. The publish-time read never creates or advances feed state. A refusal is `-32602` with `data = { admission: "not-admitted", verdicts: [{ authority, verdict }] }`.
- **Status cache and drive.** `exchange` keeps `status_cache` (key `<issuer_did>|<member_did>`) and `authority_state` (key `<issuer_did>`, including `pass_started_at`, `full_read_started_secs`, `last_error`, `last_full_secs` and `full_after_member`). A separate `node_state` collection holds the non-exported prune marker and `policy_rewrite` cursor. `exchange.drive` runs up to 5 rounds under a 3 s deadline (`DRIVE_WORK_MS`), measures the deadline after each member, saves its cursor and error after each page, and starts no call unless the remaining budget covers the 2 s source timeout. The wake runs every 60 s and on `membership.status` with `timeout_ms = 5000`. A change pass restarts at the first page's `answered_at_secs - 60` (D-EM-6); a full read runs beside it and deletes only rows not returned and last read before it started, rewriting the deleted members' windows. A cache row counts until a read replaces it; there is no 24 h stale guard in F1a. Unchanged evidence updates only `read_at_secs` and skips the index rewrite when the row is marked `listed_windows_synced`; a cache row is marked unsynced before its evidence's windows are rewritten and synced after, so a crash between the writes is repaired by the next read of the same evidence; a publish-time read also stores its row unsynced so the next feed read rewrites the member's existing index windows for that evidence. A feed call failure writes `last_error` and saves it with the cursor. A hide-decision read error fails the window rewrite instead of treating the intent as unhidden. `exchange.import` computes its one bounded drive deadline before the import work.
- **Bulk `membership.status` event subject.** The node event bus refuses an empty subject. `membership.rebuild_all` (run by `membership.import`) records its single `membership.status` event with subject `"*"` instead of no subject. The exchange wakes on the kind alone and ignores the subject.
- **`membership.status` rows and pruning.** A status row with empty evidence is kept and carries `empty_since_secs`; `membership.changes` queries only empty rows older than 30 days, at most 100 per call. A prune failure does not fail the page (guests have no log interface).
- **Hides.** The exchange's own `exchange.hide`, `exchange.unhide` and `exchange.decisions` sign `moderation-decision` records of scope `intent`. `member.suspend` on `membership` refuses scope `intent` with `data.code = "scope-not-supported"`. `exchange.publish` refuses an active hide with `data.code = "hidden-by-exchange"` and `data.decision`, while a withdrawn version is still accepted.
- **Backup split.** `membership.export` sections: `authority_settings`, `members`, `credentials`, `revocations`, `authority_decisions`. `exchange.export` sections: `exchange_settings`, `publications`, `publication_log`, `sources`, `held_memberships`, `trusted_authorities`, `hide_decisions`. Each import checks unknown sections before schema versions, then writes all rows in one pass; `membership.import` rebuilds statuses and emits the bulk event, `exchange.import` rebuilds the index and runs one bounded drive. `roymctl backup` and `roym_restore_e2e.rs` import `membership` before `exchange`.
- **Hub and `roymctl` part 2.** The Hub SynOrg screen has Membership and Exchange parts with one **Set up both** button that calls `membership.set-settings`, then `membership.info`, then `exchange.set-settings` with mode `members` and the own authority. Exchange `info.policy.authorities[].address` is what the Hub passes to `trust.probe` and `trust.add`; `exchange.probe-info` carries the policy for that. `trust.probe { address }` is a new local owner method under `trust.` that asks the authority's own `membership.info` for its name and DID without storing a row; the trust offer shows that name as self-reported by the authority and shows the exchange's label only as what the exchange calls it. The F1a Exchange screen has no friends editor: the wire field stays and existing rows are preserved until F5 adds the feature. `roymctl roym membership` holds `serve`, `member`, `credential`, `revocation` and `status`; `roym exchange serve` reads `membership.info` and builds the own-authority policy unless `--open` is passed; `roym exchange hide|unhide` are added; `member suspend --intent` is removed.

- **`membership.info` carries the authority's address (plan deviation 2).** `membership.info` answers `address`, the service's own routing id (`admit::service_id`). The Hub's "Set up both" action and the trust offer read it to address the authority; the earlier info shape did not name it.
- **Two feed read orders (plan deviation 3).** `membership.changes` reads `since_secs = 0` pages in `member_did` order and `since_secs > 0` pages in `(updated_at_secs, member_did)` order (D-F1a-4).
- **No `authority_address` in the F1a status cache row (plan deviation 7).** `status_cache` rows do not store `authority_address`; F1b adds it with authorities on other nodes.
- **Same-second credential supersession.** `credential.issue` chose the credential to supersede by `(issued_at_secs, record_id)` among all rows; two credentials issued in one second could chain to the wrong predecessor and leave two non-superseded credentials. The authority now skips rows that another credential names in `supersedes` when choosing the current credential, so the next issue supersedes the actual current one even within one second. Unit: `crates/roym_membership/src/app/credential_ops/tests.rs` (`same_second_supersedes_chain_picks_the_latest_credential`).
- **Part 3 rename and `inbox` shell.** `crates/roym_directory` is `crates/roym_exchange` (package `syneroym-roym-exchange`; WIT package `syneroym-roym:exchange@0.1.0`, world `exchange`). Every exchange method is `exchange.*`; `exchange.search` takes `{ query }`; the guest, native and parity names are `Exchange`/`NativeExchange`; `roym_core::exchange` and `roym_core::method::exchange` replace the old modules; constants are `EXCHANGE_READ_LIMIT`, `EXCHANGE_ROW_LIMIT` and `EXCHANGE_PAGE_SIZE`; `ThumbSource::Exchange` is the wire value `"exchange"`. Each crate keeps its own schema version. `roymctl roym browse` spells its flag `--exchange` (not `--directory`) so no user-facing command keeps the old service name. The Hub Exchanges tab and its Fluent ids use `exchanges-*` and `tab-exchanges`; `SIGNING_SERVICES` contains `exchange` and `membership`, not `inbox`. `crates/roym_inbox` (`syneroym-roym-inbox`) is the `inbox` shell: `public`, no dependencies, no mailbox, an empty `WIRE_REACHABLE`, only the local `inbox.ping`, and `status` with literal `schema_version: 1` (no backup schema constant); it is excluded from signing, backup/restore and export lists and its unit test asserts no outbound call. The old `directory.*` methods answer `-32601` locally. The parity split is `exchange.rs` and `exchange_publish.rs`, the old oversized-file entry is gone, and the new contract and word guards are `contract_membership.rs`, `old_service_word.rs` and `old_service_word.test.ts`. The `outbound-calls` xtask gate (`xtask/src/outbound_calls.rs`, wired in `xtask/src/verify.rs`) enforces EM-3's source scan and `cargo metadata` dependency rule. Story 90 runs on the two demo nodes, so Bob, the exchange's owner, is the searcher and issues the credential from the Membership panel; Alice publishes.

- **F1b: the stale rule is per authority (plan deviation 1).** `is_stale` (`crates/roym_exchange/src/app/status_cache/stale.rs`) uses `max(86 400, 2 × status_cache_secs)` from `last_ok_secs`, or from `first_seen_secs` when the authority never answered. `first_seen_secs` is saved by the first try, whatever its result. A stale authority admits nothing and lists no member. `exchange.info` and `exchange.authority-states` use the same function.
- **F1b: no `exchange.add-authority` (plan deviation 2).** `exchange.set-settings` takes remote authorities and probes each new one with `membership.info` in one batch (`crates/roym_exchange/src/app/synorg/authorities.rs`). Refusals are `issuer-mismatch`, `authority-unreachable` (`data.reason`: `unreachable`, `busy`, `too-many`), `duplicate-authority` and `not-own-authority`, each with `-32602`. `authority-not-supported` is gone.
- **F1b: `exchange.info` and a new owner method (plan deviations 3 and 4).** `exchange.info` answers `address` and `authorities` (`issuer_did`, `label`, `last_ok_secs`, `stale`), never `last_error`. `exchange.authority-states` (local, owner) answers the full state per authority, with `last_error` as one code word (`not-a-reader`, `no-authority`, `issuer-mismatch`, `answer-too-large`, `bad-answer`, `too-many-rows`, `too-many-pages`, `store-failed`, or a transport word such as `unreachable` or `timed-out`) and `reading` (a pass or a full read is open).
- **F1b: feed and status answers are checked (plan deviations 5, 6 and 12).** The `status_cache` row has no `authority_address`. An answer that names another issuer, or none where the field is optional, is refused and stored nowhere; a `membership.changes` answer without its issuer is `bad-answer`. A page over 768 KiB, a repeating `next`, too much evidence or a pass over its member bound is refused with its code word, and a failed call does not stop the drive on the other authorities (`check_feed_page` in `crates/roym_core/src/exchange.rs`).
- **F1b: batch size, own first, and a fallback (plan deviation 7).** One batch holds at most 8 calls (`MAX_FEED_CALLS_PER_ROUND`). The own authority is read first, alone. Remote work is given out round robin. A whole-batch busy answer falls back to plain calls. A failed remote authority is left out of later rounds of the same drive and, after `last_error_secs`, out of drives for the next 60 s.
- **F1b: the search guard reads a stored window.** `status_cache` rows carry `valid_from_secs`, `valid_until_secs` and `intent_suspensions`, computed once from the evidence when the row is written (including publish-time rows). `listed()` reads those numbers, and `valid_pairs_for` reads the membership window and keeps the evidence check for the pairs it returns (at most 2 per result). T18 now measures about 0.7 s on the WASM build, and its test budget is 1.5 s. The backlog row is closed.
- **F1b: the reader list (plan deviations 8 and 9).** `membership.readers`, `.add-reader` and `.remove-reader` are local owner methods. The list holds at most 32 exchanges and each label at most 64 bytes. The `membership` backup gains a `readers` section and its schema version is 2.
- **F1b: own or remote is decided by the issuer DID (plan deviation 10).** An authority of the same owner identity on another node is treated as own and refused with `not-own-authority`. A backlog row records the limit.
- **F1b: the publish-time read uses plain calls (plan deviation 11).** `crates/roym_exchange/src/app/admission.rs` first admits any non-stale authority whose cached row is fresh and valid, with no call. Then, own authority first and then in policy order, it makes a plain `membership.status` call. A stale authority is not called and gives `Unknown { reason: "authority-stale" }`. An authority whose `last_error` is set, or with less than 2 s left of the 4 s read budget, is not called and gives `Unknown { reason: "authority-unreadable" }`; a failed read gives the same. This reason is new. The read never writes `authority_state`, so a publish before the first drive reads the authority again each time. Open mode makes no call.
- **F1b: each authority call is tried once.** The membership calls were marked idempotent, so the substrate retried a dead peer three times and a publish took over 6 s and was cut off by the guest's 5 s limit. `membership_call` now sets `idempotent: false`; the next wake or publish is the retry. Found by the two-node substrate test.
- **F1b: a first page that stored nobody no longer skips its members.** `apply_initial_page` (`crates/roym_exchange/src/app/status_cache/feed.rs`) set the full-read cursor to the page end before storing. A page that stored nobody (the budget was spent, or the store failed) skipped up to 100 members until the next full read. It now stores first and keeps the cursor at the last stored member, or starts the page again. Found by the 2 000-member load test.
- **F1b: the page limit adapts, passes are bounded by members, and a failed authority waits 60 s (plan deviations 13 and 16).** `authority_state` gains `page_limit` (100, halved on a timeout down to 10, raised again on success), `first_seen_secs`, `stale`, `last_error_secs`, `change_members`, `full_members` and `rows_counted`. A change or full pass processes at most `MAX_FEED_MEMBERS_PER_PASS` (50 000) members; reaching that bound ends the pass with `too-many-pages`, resets its cursor and counter, and defers the next try to the normal due time. `too-many-rows` counts only newly created keys, with the authority's row count read once per pass; hitting the row cap ends the pass the same way. A remote authority with a recorded error is not due until 60 s after it.
- **F1b: index rows carry `listed_by` (plan deviation 14).** The search guard checks that authority's stored window first; `listed_by` is chosen only among windows active at the rewrite time (`win_from <= now < win_until`), and windows that already ended do not widen the union's start.
- **F1b: `exchange.import` (plan deviation 15).** It runs its one bounded drive with remote authorities and does not probe the restored policy's authorities.
- **F1b: tests that differ from the plan.** T35 settled in 2 WASM drives locally and allows at most 8 as a hang guard; a loaded CI machine can need more drives because the 3 s drive budget stops a drive early, so every WASM drive that answers `again: true` must show either at least two rounds or at least one second spent. A one-round regression fails that check. T13 checks that the authority cursor (`since_secs`, `after_member`) changes after every drive that returns `again: true` on both builds. T31's burst publishes from the exchange's own owner through the local gateway while a drive reads the live authority; verified-caller call shapes are T12. T31's second case is its own substrate test that stops both authorities before the first drive and checks the publish waited and wrote no error state. The "8 authorities and the own one" case of T18 cannot exist, because a policy holds at most 8 authorities; "own alone before the batch" is a `drive/tests.rs` test. The publish-time tests live in `status_cache/tests/publish_read.rs` and `admission/tests.rs`, not `batch.rs`. Story 92 trusts Alice's guild with `trust.add` over the Hub's RPC: the Trusted authorities list has an add form only through an exchange's first authority, which is Bob's own guild.
- **F1b: the concurrent publish burst is three.** `roym_membership_remote_e2e` sends `BURST = 3` publishes, not 4: with four concurrent publishes the concurrent authority-state read raced the 2 s guest-HTTP admission timeout. Three leaves one web slot for that read.
- **F1b: story 92 uses the category `cook`.** D-EM-12 says `cooking`, but the base taxonomy has no such code. Its code is `cook`.
- **F1b: a search result carries every valid pair, not only the first.** The plan lists the pairs from each listed authority (two per member at most). The first F1a code kept only the first pair, so a member of a second authority was labelled `unknown-authority` when the first authority was not trusted. `exchange.search` now returns all valid pairs (at most 2) for each member in `memberships`. The wire shape did not change. `memberships` was already a list. The browse page cap counts every pair.
- **F1b: `roymctl`.** `roym exchange serve --authority <address>=<issuer_did>` (repeatable), `roym exchange authorities`, and `roym membership reader list|add|remove`. A remote authority's label is its address.

**Written while building F2 (2026-12-19).** These rows implement section 2.3 of the F2 plan and the choices above.

- **Q1: one bid row per deal.** `transaction.bids` lists each quote id (deal), not each bidder. `BidsOutput` carries `intent_id`, `latest_record_id`, `bids` and `truncated`; each `BidView` has `conversation`, `bidder_did`, `quote_id`, `quote_record_id`, `sequence`, `version_count`, `state`, optional `decline_code`, `answers_record_id`, `gives`, `receives`, `totals`, optional `difference_minor`, `quote_expires_at_secs`, optional `home_exchange` and `notices`. An accepted deal is `accepted` only when both receipt halves exist; an unrefused counterparty half alone is `accepting`, and a refused half is `not-formed`. The list sorts open rows first and cuts at 200 rows with `truncated`.
- **Want publishing and schema versions.** `exchange.publish` takes a want, refuses a want past its close time with `data.code = "want-closed"`, and carries the record verifier's own code in `data.code` (for example `want-area`) when verification fails. `exchange`'s schema version goes from 11 to 12 for `published_to` and `withdrawals`; `transaction`'s goes from 12 to 13 because exported quote pointer rows include `want_intent_id`. No migration is written before release.
- **The want index row and search.** A want's index row takes its one area and its budget as price columns, and gains `kind` and `closes_at_secs` (an offering's row uses `2^53 - 1`). Search filters by `kind` in SQL and excludes a want at or past `closes_at_secs`. The federated query library accepts a verified want hit only when the query asked `kind: want` and refuses an offering hit for `kind: want` with `not-a-want`; `MergedHit` gains `kind` and `want`. `exchange.import` accepts a bundle with a want, and `shop.*` still never serves one.
- **No `first_page` in a published want.** The answer to `exchange.publish` has no `first_page`: it needs the hard filters (F3) and matching (F4).
- **Closing a want and the wake.** `transaction.close-want` saves the withdrawn want version, queues declines for every open bid, sends at most 10 declines inline and reports the rest in `pending_declines`. `decline_waiting` sends at most 10 queued declines per run, oldest `created_at_secs` first, and keeps a try count on each row: a refusal with `-32602` that cannot change, or a row after 5 tries, is deleted, and `transaction.drive` reports `again` while rows remain. It records one `transaction.want-closed` event with the intent id after the save, and `exchange`'s wake adds `transaction.want-closed` to its event list.
- **Withdrawal marks (Q5 (a)).** An exchange writes one `withdrawals` row per intent (`intent_id`, `record_id`, `issued_at_secs`, `received_at_secs`, `closes_at_secs`) only when it already holds a publication for that intent. `check_not_stale` treats the mark like a stored publication until `retention_secs` expires; a withdrawn want leaves the search index at once. `published_to` rows also store `kind`, optional `closes_at_secs`, `checked_at_secs` and `done`; a want row is marked `done` past its close time.
- **Withdrawals ride the exchange drive.** The drive sends withdrawals before its feed work and also when the node has no exchange settings; a feed error does not stop them, and a withdrawal-step error goes to the drive's `warnings` reply, leaves `again` alone, and still lets the feed work run. The next 60 s drive or event retries a failed step. It reads live want rows from `published_to` (never `catalog intent.list`) with one indexed filter, sorts by `checked_at_secs` then `published_at_secs` in the guest because the data layer returns rows in id order only and has no payload sort or limit, caches one `catalog intent.get` per intent id per drive, examines at most 100 rows, and stops examining after 1 s measured from the start of the step (including row writes; `again` while rows remain). It sends at most 20 withdrawals. A send starts only while 2.5 s of the 5 s wake remain, at most 2 queued sends start per drive, the `withdrawal` state is stored before the enqueue, and the own exchange is applied in process only on success. A try is counted for enqueue refusal, in-process error, `Rejected`, `GivenUp` and a missing status queued again with the same key; 5 tries stop the row with `stopped`, which the drive skips and `exchange.published-to` shows. Withdrawal keys are short digests of the address, record id and try count. Offerings are never sent withdrawals, and their `published_to` rows are never deleted; each intent is capped at 16 rows, and a 17th new address is refused with `published-to-limit` before the remote call. A withdrawn want row is pruned 30 days after it was last published.
- **Bid intake checks and caps (Q4 and hostile input).** A bid is a quote with `want: { envelope }`; the bidder's node verifies the want, checks it is active and before its close time, refuses its own want, and opens the conversation with the wanter. The wanter's node files a bid only when the want is its own, active and past no close time; otherwise its drive declines with `deal-decline` `want-unknown` or `want-closed` and no person action. A bid on an older version of the same want is filed with the notice `answers-earlier-version`. At most 3 open bids from one bidder DID on one want and 100 open bids on one want are stored; over either cap, or when the bidder's value overflows, the node sends no reply and stores no quote. Automatic declines for `want-unknown` and `want-closed` share a cap of 5 per sender DID per UTC day; counter rows older than 2 days are pruned by `decline_waiting`. `transaction.bids` adds `home-exchange-not-published` when a bid names no exchange or one not in the want's `published_to` rows (including a withdrawn row), and `kind-not-in-gives` when the bid asks the wanter to give a resource kind its want does not list. A withdrawn want does not add `answers-earlier-version` to its bids.
- **`home_exchange` and `found_at` (Q2 (a)).** `EnquiryPayload` gains optional `found_at`, which must be a `did:key` and is copied from the first merge-order source by the Hub. `quote.set` fills `home_exchange` for an enquiry quote from `found_at` only when `exchange.published-to` shows a non-withdrawn publication there, is refused if input sets `home_exchange` itself (`home-exchange-set-by-node`), and warns without failing when the local exchange read errors. For a want bid, the bidder's node copies the bid input's optional `home_exchange`, which must be a `did:key` (`home-exchange-invalid`). The as-listed automatic acceptance accepts `home_exchange` equal to the enquiry's `found_at`, accepts an absent one only when the enquiry has no `found_at`, and refuses any other value.
- **A revision must keep its answer kind and request.** A quote revision that answers another answer kind or request record id is refused on the sender and on the receiver. For a want it must keep the same `intent_id`, while a newer want record is accepted; for an enquiry and a demand the same request record id stays required.
- **Decline codes.** `DECLINE_CODES` gains `want-closed` and `want-unknown`; both have Hub sentences in `en.ftl` and `hi.ftl`.
- **Supporting fix: `roymctl` readiness waits are 30 seconds.** `online_client`, `roym address`, service/identity/security preflight and the `app`/`supervisor` preflight timeout waited 5 seconds for a node to answer `readyz`; under full-workspace test load a healthy node can take longer, failing tests with "Timed out waiting for did:… to become ready". The waits are 30 seconds now. No behaviour changes once the node is ready.
- **Hub, story and checks.** The Wants tab is a lazy chunk (`crates/roym_web/ui/src/wants/`), with the want editor (all fields except required attributes), publishing to ticked sources, the bid list with totals, notices, state and 200-row truncation, Close with a confirm and pending message, and a stopped withdrawal shown. The Exchanges tab has an Offerings/Wants switch; a want hit draws via the want display hook point and opens the quote form in bid mode, sending `want` and `home_exchange`. The quote card says "Your bid on a want" to the bidder and "Answers your want: <title>" to the wanter; a bid row shows `version_count` as its quote version. Revising a bid from its quote card fetches the want envelope with `exchange.find { kind: "want", intent_ids: [intent_id] }` and `exchange.run-envelope` (no envelope is stored with the bid), with or without a bid form input; if no source returns it, the form says the want is no longer available (`quote-want-unavailable`). Opening the bid list calls `transaction.drive` before `transaction.bids`, and Accept/Decline redraw the list. `quote_form/bid.ts` holds the bid submission (want envelope resolution, revision lookup, `home_exchange`, opening the conversation), the bid banner and the revision envelope lookup; `quote_form/form.ts` is 868 lines. `exchanges/kind_switch.ts` holds `buildSearchKindSwitch`; `screens/exchanges.ts` is 799 lines. A forwarded want is drawn through the same hook point. Story 91 uses one bidder's two offers under Q1 (a).

- **F3: query fields and WIT shape (plan 2.3).** `BrowseQuery` gains the fourth field `categories` as `Option<Vec<String>>` beside `category`; an explicit empty array is refused (`categories`) instead of being treated as absent, and output omits `None` or empty. No category facet is computed when `categories` is set, and `Skip::Category` skips `categories` too. The data-layer read is the new WIT function `query-ranked` with `ranked-options` and `ranked-record`; because `record` is a WIT keyword the field is `%record` on the wire and remains `record` in Rust. Every host runs the same ABAC after-step and field masking as `query`, a short ranked page has no cursor, and a limit above 1000 reads 1000. `AreaMatch` gains `remote`; the canonical area precedence is geometric, named, remote, no-area-stated, not-queried. `roym_core::area` gains `center_distance_m` and `radius_m` (circle radius, bbox half diagonal). Relevance weights are constants in `roym_core`; with no text relevance keeps the first-200-by-id read and reports `truncated.results`.
- **F3: client check and new local methods (plan 2.3).** `exchange.find` runs `browse::check_result` inside the candidate check and refuses a hit that fails the query with reason `fails-query`, counting it in the source's `refused`; a later copy from another source is still tried. Each hit gains `area_match` and `distance_m` (metres from the query centre to the nearest stated area centre, geometric queries only). `exchange.find-for-want { intent_id }` reads the person's own want through `catalog intent.get`, refuses `want-unknown`, `not-a-want` and `want-closed`, builds the query with `matching::query_for_want` and runs the shared find. `transaction.counterparties { limit? }` returns distinct counterparty DIDs from agreements, newest first, default 200 and at most 500. Both are in their service method tables and the developer guide.
- **F3: wire slot (plan 2.3).** Every verified wire call to `exchange` takes one of 600 slots an hour, shared with `obligation`'s code in `roym_core::wire_slot`. A refusal is `-32602` with message `rate-limited` and no `data`; `obligation` keeps its 60-hour limit and keys. Same-node calls (`Caller::Internal`) do not count, and a `Verified` call whose DID equals the exchange's own service id also skips the slot row. `exchange.drive` deletes old counter rows in bounded pages, at most 200 rows examined per drive, continuing from the last examined row, inside the first second of its budget. The exchange keeps its salt and counters in `wire_slots`.
- **F3: Hub details.** The shared filter panel gains the in-return section ("What I can give": money, EEPs, goods categories) and the "Include offerings without a price" checkbox; the Exchanges search gains the For you / Relevance / Newest menu (default For you) and sends `sort: relevance` for For you and Relevance; the wants screen adds **Find offerings** with the notice and hit cards, and the want editor gains the required-attributes picker. The want editor's gives control is now three checkboxes (money, EEP, goods or service) so one want can state money and EEPs together. The busy text (`This exchange is busy. Try again later.`) and source error words live in `exchanges/source_errors.ts`; the cut message is `More results exist; narrow the search.`. Hub source `exchanges.ts` stays under the line cap. Story 93 covers the visible path.
- **F3: tests and docs close-out.** `roymctl roym exchange find` gains `--sort`, `--in-return`, `--include-unpriced`, `--include-remote`, `--price CUR[:MIN][:MAX]` and `--for-want`; parsing and its tests live in `roymctl/src/commands/roym/find_filters.rs`. Parity scenarios 333 to 337 give the SQL-vs-evaluator, want-description, slot, ranked-200 and find-for-want checks on both builds. `catalog` and `exchange` schema versions stay 11 and 12; old exchange index rows need `exchange.reindex` and old catalog browse rows need the offering saved again or a bundle imported.

**Written while building M08F F4 (2026-12-21 to 2026-12-22).** These rows implement section 2.3 of the F4 plan and record the implementation choices.

- **Standing wants are the want rows of the search index.** There is no `standing_wants` collection; an offering job reads the index rows of kind `want` through the `kind` index and checks `notify`, the listed window, close time and matching. Forwarded wants (F5) will need their own store.
- **The drive's order and time.** `work_queues` runs the allow-list push on every node, reserves time for match jobs and queued rows before the feed rounds, and turns a feed-step error into a warning so the new steps still run. When work waits, `feed_deadline` floors the reserve at the current time plus one source timeout and a small margin, capped by the drive deadline; without that floor a short three-second drive skipped the feed entirely while a job waited and broke the existing suspended-member contract test. The feed keeps its full time when only future-dated queue rows exist.
- **Same-node notifications are sibling calls.** A receiver on the exchange's own node is called as a sibling with `Caller::Internal` (daily slot key `internal`); queued calls use `deposit_first: true`.
- **EM-32: the exchange stops on any final refusal**, not only on `muted` (owner answer Q2 (a)). Each stop ends 24 hours after it is written; the exchange checks the frame size before sending and leaves a `too-large` row unsent; a stop behind a mailbox can come late or never (P8).
- **EM-30: the inbox daily limit keeps the word `rate-limited` and is retried later** (owner answer Q3 (a)). Both day keys start with `day:` and the inbox prunes old counters (P1); a refused row stores `not_before_secs` and counts `daily_limited` once per row per day (P6). `inbox.notify` checks the caller, owner issuer (`not-yours`), shared size cap, repeat key, expiry (`expired`), mutes, the matched signature and the payload key and role, then the day slot just before the write (P9, P22).
- **Own issuer consent check.** `inbox.notify` carries `own_issuer` from the exchange's verified index row; the inbox compares it with `signing::owner_did` and refuses `not-yours` before a slot; the exchange's day key is `(inbox_address, own_issuer)` (P2).
- **The allow-list is capped at 256 entries**, sources first (D-F4-9), and `publish-to-source` pushes the list with a new target before its remote call (P19).
- **The first page of IM-9 comes from the client** (owner answer Q1 (a)): `exchange.publish` keeps its answer and the Hub calls `exchange.find-for-want { intent_id, published_only: true }`, which skips the person's own issuer. When a want has more than 8 live `published_to` exchanges, First matches asks the 8 with the newest `published_at_secs`; older ones are not asked.
- **Notification queue states and bounds** (D-F4-7, D-F4-8): `done` and stopped `sent` rows stay until their memory time (`keep_until_secs`: the want's close time or 30 days after queueing, whichever is earlier), withdrawal or an `inbox_address` change; `retry_until_secs` is for sending only; a new want version does not re-send an old match; `Ok(None)` and `GivenUp` never re-enqueue; a queued row is rechecked at send with `dropped_stale`; the size cap is a shared constant below 64 KiB counted after JSON escaping, and size drops count in `notifications_oversize`; sent rows are polled oldest-polled first by `last_polled_secs` and never reserve feed time or set `again`; the 5 000-row cap counts only pending work (`queued` and unstopped `sent`), while finished rows have their own 50 000-row cap and oldest-evicted count `notifications_evicted`; `inbox.list` answers at most 768 KiB with a cursor. `exchange.info.matching` also carries `notifications_stopped`, the count of final refusals that wrote a stop.
- **A failed `after_publish` step does not fail the publish and is not reported in its answer.** `exchange.publish` has no warnings field; the failure is recorded in the exchange's durable warning log (`node_state`) and the next drive reports it in its `warnings` reply. A same-version replay does not repair it; only a new version is matched. The publish answer stays as it was.
- **The Hub offers a Bid button on an offerer match (owner decision 2026-12-22).** The plan's D-F4-14 gives the Matches card an **Open** button only. For role `offerer` the matched intent is a want, so the card shows the want details and a **Bid** button that opens the quote form with the notification's `source_exchange` as `home_exchange`; it does not open the person's own offering under **Open**.
- **`roymctl` has no `roym intent set` or `roym wants find`.** The repository had neither command, so `roymctl roym exchange find --for-want <id> --published-only` gives the published-only find, and the new `roymctl roym inbox` group gives list, mute, unmute, mutes and mark-seen. Setting `notify` from `roymctl` is left to the Hub and is a backlog row.
- **Hub strings and size.** Every visible string has English and Hindi entries. After the F4 review fixes, the lazy Matches chunk measured 8,555 bytes raw / 3,023 bytes gzip and the `exchange` WASM measured 2,544,521 bytes. The owner accepted larger stops on 2026-12-22 for the Bid button, list paging and queue fixes: Matches chunk 9,216 raw / 3,072 gzip, `exchange` 2,799,616 bytes; the Hub main script measured 102,318 bytes gzip, under its 112,640-byte stop. The other stops do not change. For the friend exchanges, the owner accepted a larger stop for the Matches chunk on 2026-12-24: 10,240 raw / 3,584 gzip. It replaces 9,216 / 3,072. If the Matches chunk or the Hub main script passes its stop in that work, the implementer records the new size and the reason here and goes on, without waiting for the owner (owner, 2026-12-24). The WASM stops still need the owner.
- **`inbox.notify` accepts unknown input fields**, like every wire method (EM-4); local `inbox` methods refuse them.

**Written while building M08F F5 (2026-12-24).** These rows implement the F5 plan and record where the code is different from it.

**Different from the plan**

- **The forwarding exchange's own page is at most 352 KiB, not 384.** Four full friend parts and the `memberships` list must still fit in 768 KiB.
- **A friend cuts its own answer to 96 KiB.** The forwarding exchange does not cut it again. Each friend part carries its own `memberships`, so the labels of one friend's results never depend on another part.
- **Results name exchanges in the list `sources`**, not in a field `source`. `sources[0]` is the first in merge order.
- **`friends` holds an address and a label.** The outcome words gain `not-started`.
- **The exchange-wide limit is one `node_state` row for each time step.**
- **Friends' wants are kept in `forwarded_wants`, and calls owed to friends in `friend_sends`.** There is no `standing_wants` collection.
- **The forwarding exchange checks a friend's match against the want before it uses it**: the want is active, was sent to that friend, the offering verifies and pairs, and this exchange does not hide it.
- **One verified caller gets at most 10 forwarded searches a minute, not 30.** The exchange-wide limit is small, so one caller should not use it up.
- **The exchange's own hides also remove friends' results and matches.** The hide window is checked before the membership check in both policy modes. If the hide decisions cannot be read, a search leaves out the friends' results and marks their parts `unreadable`, and `exchange.forwarded-match` answers an internal error.
- **A friend's match envelope leaves the notify queue when the row is sent.** Queue counts use filtered counts, and due and sent rows are read in bounded pages; finished rows are evicted oldest first in bounded pages.
- **An offering job gives each friend an equal share of the 500 forwarded wants it reads**, and `wants_cut` rises when any friend has more than its share. A forwarded want job stops at 50 matches and counts that cut in `notifications_cut`.
- **The forwarded want row and its match job cannot share one data-layer batch**, because they live in different collections. The job is written first and retries while the row is still missing.
- **A search with 8 `visited` entries does not forward**, because adding this exchange would exceed the limit.
- **A remote exchange's friend label is shown with a short address and kept per answering exchange.** Match cards shorten an unknown exchange or sender address.
- **Two exchanges on one node cannot forward wants to each other**, because a call inside one node carries no sender identity. Searches work.
- **A want version with no `inbox_address` goes to the friends that already have it** and stops matching there.
- **A closed want has two refusals.** A want that was signed in time and is now past its close time is refused with `want-closed`, as `exchange.publish` does. A want whose close time is before its own signing time fails earlier, in the record check, with that check's message.
- **The limit of 1 000 kept wants for one friend applies to every new row**, also for a withdrawn or paused version.
- **A notification about a match that stayed on the same node shows only the exchange where the match was found.** The caller of that call is `internal`.
- **`exchange_browse_source.json` and the `exchange.find` golden shapes also changed.** `wire_limits` takes the search parameters, and `app.rs` reads the method name.
- **The notify queue and the stale check were split into smaller parts** before friend work, and `current_publication` was added for the function length limit.
- **The Hub card moved to its own file** with `membershipLine` and `sourceLabels`, to avoid an import cycle. The slow friend used by the tests is in `slow_friend.rs`.
- **The anonymous-search case is tested only in unit tests**, because an anonymous caller cannot be made over the network in the two-node tests.

**Found at the M08F close-out (2026-12-26).** Every `EM-*` row is met in the code. Test locations were corrected in EM-11 and EM-30.

- **The traceability matrix has one row for each `EM-*` criterion, and no `VX-*` or `IM-*` rows.** The Close-out section planned all three. The `[P2P-DSC]`, `[DIR-SYN]` and `[ROY-FED]` rows cover the rest.
- **EM-30:** the size limit of an `inbox.notify` request is 48 KiB (`MAX_NOTIFY_FRAME_BYTES`), not the 80 KiB of the design text.
- **EM-40:** `inbox` is not in the backup, so a restore loses the mutes and the stored notifications (backlog).

**Friend exchange sizes and times.** On the release WASM build, a find over 8 sources with full friend parts takes 0.65 s (native 0.32 s) and the worst own-search page 0.53 s, all under the stops in the F5 plan. The Hub main script is 103 952 bytes gzip (stop 112 640) and the Matches chunk 8 738 bytes raw, 3 093 gzip (stops 10 240 and 3 584). The `exchange` WASM is 2 813 438 bytes on a clean Linux x86-64 build with Rust 1.101.0 at `df6a1b59` (the reference build; 13 822 bytes over its stop of 2 799 616, and within the 2 816 120 bytes the owner accepted on 2026-12-25). A clean macOS aarch64 build at `d36d17b8` with Rust 1.101.0 is 2 812 504 bytes. Use the Linux x86-64 build as the reference for this limit. `inbox` (821 120) and `catalog` (1 681 469) are under theirs. The drive that runs one offering job over 500 local and 500 forwarded wants takes 2.0 s on the release WASM build (2.5 s on the debug test build), **over the plan's stop of 1 s**; the owner accepted this on 2026-12-25, and the time was not measured again after the code review fixes. The forwarded wants are the larger part: 1.7 s with 500 of them alone, 0.43 s with 500 local wants alone, because each match for a friend writes one `friend_sends` row. The next drive, with no job left to run, took 0.87 s. These times are for a whole drive, with the notifications and friend sends it also did (every send failed at once in the test); the job was not timed on its own.

**Hub strings and behaviour.** Every new visible string has English and Hindi entries. The publish screen says which friends get the want, and a match from a friend shows where it was found and who sent it.

**Changed while building M08G (2026-12-28).**

- **EM-28: an as-listed quote with no home exchange is no longer accepted by itself when the enquiry has `found_at`.** Which quotes name a home exchange does not change. The buyer can still accept such a quote by hand. Without this, a deal could form that nobody can publish anything about, although the buyer found the offering at an exchange.

**Changed while building M08G (owner, 2026-12-31).**

- **EM-15: the exchange's own removals do not cover evidence and opinions that a friend sends.** For intents, the exchange's hide also covers what its friends send. That does not change. A friend's part of an evidence read is passed on as it came, also when this exchange removed the signer. The part names its source, and the friend's totals would not fit its records any more.
- **The forwarding permit and limits now serve evidence reads too.** A forwarded evidence read takes the same one start in each 2 seconds as a forwarded search, so at most 2 forwarded calls wait at once with both kinds mixed. It has the same limits of 10 a minute for one verified caller and 60 a minute for one forwarding exchange, counted apart from searches. The rules of EM-33 to EM-37 for search do not change.

## Close-out

Before merge, update the living docs so they describe the result. Then set `status: done` and fill in `living-docs-touched` and `demo`. Expected changes:

- `docs/system-requirements-spec.md`: `[DIR-SYN]` becomes the membership authority with trusted authorities in place of pinned sources; `[P2P-DSC]` describes exchanges, wants, matching and one-hop friends.
- `docs/system-architecture.md`: the three services in place of `directory`, and who calls other nodes.
- `docs/roym-integrated-experience-spec.md`: roles, search (D1), the Records table and the Hub tabs.
- `docs/developer-guide.md`: the Directory section, the "Build a Roym client" search part (6.6), the data-layer section (the ranked text read), and the ports and services lists.
- `docs/TERMINOLOGY.md`: authority, exchange, publishing policy, membership status, trusted authorities, `inbox`.
- `docs/demo/demo.md`: the directory steps.
- `docs/planning/traceability-matrix.md`: the `VX-*`, `IM-*` and `EM-*` rows.
- AGENTS.md: the services paragraph, which also fixes its two sentences about `CallTarget::Service` (fact 11).

Record anything postponed in [deferred-backlog.md](../../deferred-backlog.md).
