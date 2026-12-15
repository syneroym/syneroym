Reader: developer.

# M08E Slice E5 Criteria Audit

This audit records passes 1 to 3 over the criteria owned or closed by M08E.

**Counts:** 94 rows — 85 met, 8 met in part (`OB-37`, `OB-45`, `OB-49`, `OB-68`, `VX-15`, `VX-16`, `VX-17`, `VX-24`), 1 later (`AG-26`).

## Pass 1 and Pass 2 Summary

- **Artifacts built (`build:roym` commands, commit `0d3f6a81`):** Hub UI bundle (`vite` + 28 `visible-text` tests), `bundle.tar.gz`, and all 8 `wasm32-wasip2` components built cleanly.
- **Pass 1 (`target/e5-audit.py` on `0d3f6a81`):** `roym-obligations` (71 rows), `roym-value-exchange` (56 rows), `roym-agreements` (52 rows) printed only `OB-43` (`deliver_drops_a_record_with_no_held_chain`) and `OB-60` (`demand_split_and_holdings_answer_not_built`). The Hub literal string check over `crates/roym_web/ui/src/*.test.ts` found all 11 strings (`renderEep`, `a quote with an eep-issue commitment`, `renderWallet`, `buildDealTerms with an EEP line`, etc.).
- **Pass 2 (`target/e5-nextest-*.log` and `target/e5-hub-ui.log` on `0d3f6a81`):**
  - Hub UI (`crates/roym_web/ui`, `npm test -- --run`): 104 test files, 1075 tests passed.
  - Unit and service crates (`signed_record`, `mailbox_format`, `mailbox`, `auth`, `app_orchestration`, `app_supervisor`, `sandbox_wasm`, `roym_core`, `roym_catalog`, `roym_transaction`, `roym_obligation`): 2466 tests run, 2466 passed, 0 skipped, no `skipping:` lines.
  - Parity, native host, core, and `roymctl` (`roym_web`, `app_host_native`, `roym_core` / `syneroym-core`, `roymctl`, `syneroym-router` non-network): 1691 passed, 0 parity/`roym_web`/`app_host_native`/`roymctl`/`core` failures, 24 `syneroym-router` network tests blocked by macOS sandbox; re-run of the 33 audited `syneroym-router` network tests (`net_iroh::tests::resolve_peer`, `proxy::tests::tracked*`) outside sandbox passed 33 of 33 (564 filtered out).
  - Substrate two-node and three-node binaries (`mailbox_service_e2e`, `mailbox_tracked_e2e`, `revoke_key_e2e`, `roym_deal_e2e`, `roym_eep_issue_e2e`, `roym_eep_return_e2e`, `roym_eep_demand_e2e`, `roym_eep_demand_mailbox_e2e`, `roym_eep_split_e2e`, `roym_statement_e2e`): 32 tests run, 32 passed, 0 skipped, no `skipping:` lines. Two-node and three-node EEP/deal/statement tests ran in 27.2 s to 375.7 s (`mailbox_service_e2e` / `revoke_key_e2e` in 5.2 s to 10.2 s; `mailbox_tracked_e2e` in 80.3 s).

## Small Gaps Scheduled for S2

Under owner decision Q3 (a) (at most ~40 lines, existing test file, no production change):

1. `AG-2` / `AG-4` / `AG-6`: add `either_party_can_give_each_eep_kind` (T1) in [crates/roym_core/src/deal/tests/eep.rs](../../../../crates/roym_core/src/deal/tests/eep.rs) so both `QuoteAuthor` and `Counterparty` are checked for `eep-issue` and `eep-return`.
2. `OB-11`: add an `expired` EEP item assertion in [crates/roym_web/ui/src/screens/wallet.test.ts](../../../../crates/roym_web/ui/src/screens/wallet.test.ts) (`renderWallet` currently tests `state: "live"` on EEPs and `code: "eep-expired"` on a decline, not `state: "expired"` on an EEP row).
3. `OB-49`: add `evidence_verify_accepts_a_compromised_sender_only_before_the_effective_time` in [crates/roym_obligation/src/app/evidence/tests.rs](../../../../crates/roym_obligation/src/app/evidence/tests.rs) to cover the compromised-key countersign branch in `evidence::verify`.

## Pass 3 Results: `roym-obligations` (OB-1 to OB-71)

| Row | Result | Evidence |
| --- | --- | --- |
| OB-1 | met | `crates/signed_record/src/revocation/tests.rs` (`a_revoked_key_entry_refuses_a_time_after_it_was_written`, `a_revoked_key_entry_round_trips_in_its_array_form`); `crates/core/src/dht_registry/tests.rs` checks anchor limit and future-time refusal. |
| OB-2 | met | `crates/signed_record/src/revocation/tests.rs` (`a_retired_key_checks_the_signer_written_time_against_the_effective_time`) tests before, at, and after `effective_from_secs`. |
| OB-3 | met | `crates/signed_record/src/revocation/tests.rs` (`a_compromised_key_needs_a_countersign_dated_before_the_effective_time`, `a_countersign_cannot_be_built_from_a_saved_or_unchecked_record`, `a_countersign_whose_own_key_is_compromised_does_not_verify`). |
| OB-4 | met | `crates/roym_obligation/src/app/views/tests.rs` checks `unknown` when anchor fails, `eep.get` refresh, and `revoked`; host/parity tests pass; Hub `wallet.test.ts` checks `"Revocation not checked"`. Test cell drops stale E3 sentence in S3. |
| OB-5 | met | `crates/mailbox_format/src/stored/tests.rs`, `crates/mailbox/src/service/tests/stored.rs`, and `crates/substrate/tests/mailbox_service_e2e.rs` (5.6 s / 5.2 s) verify signed `stored` receipts and field binding. |
| OB-6 | met | `crates/mailbox_format/src/proof/tests.rs`, `proof/tests/stored_time.rs`, `proof/tests/revocation.rs`, `crates/roym_core/src/eep/evidence/tests.rs`, `crates/roym_obligation/src/app/evidence/tests.rs`, parity `demand.rs`, and `roym_eep_demand_mailbox_e2e.rs` (373.9 s). |
| OB-7 | met | `crates/roym_core/src/eep/tests.rs` (`a_version_with_an_unknown_field_does_not_parse`) and Hub `templates.test.ts` (`renderEep`, standard sentence + no free text). Test cell names `templates.test.ts` in S3. |
| OB-8 | met | `crates/roym_core/src/eep/tests.rs` (`the_derived_id_is_stable_and_differs_per_origin`) and `crates/roym_obligation/src/app/issue/tests.rs` (`issuing_twice_signs_once_and_returns_the_stored_version`). |
| OB-9 | met | `crates/roym_obligation/src/app/issue/tests.rs` (`a_fence_loser_returns_the_stored_version_and_keeps_one_row`). |
| OB-10 | met | `crates/roym_core/src/eep/tests.rs` (`a_version_signed_inside_an_expired_certificate_still_verifies`). |
| OB-11 | met (gap fixed in S2 by `shows an expired EEP row with the Expired state word` in `wallet.test.ts`) | Service tests in `views/tests.rs`, `claim/tests.rs`, `resolve/tests.rs`, and `demand/tests/issuer.rs` cover clock, claim/split/demand refusal, and resolve; Hub `wallet.test.ts` covers the expired EEP row. |
| OB-12 | met | `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`) and `roym_transaction/src/app/tests/eep/filing.rs` check one-node active-offering gate. |
| OB-13 | met | `crates/roym_obligation/src/app/issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`, `an_offering_with_no_price_offers_no_currency`) and `crates/roym_catalog/src/app/intent_ops/tests.rs`. |
| OB-14 | met | `issue/tests.rs`, `receive/tests.rs`, `roym_transaction/src/app/tests/eep.rs`, and `roym_eep_issue_e2e.rs` (`the_writer_issuer_issues_to_the_counterparty`, 27.2 s) verify issue, card filing, mismatch refusal, and restore. |
| OB-15 | met | `receive/tests.rs` (acknowledges once, repeat no-op) and `roym_eep_issue_e2e.rs` (`the_counterparty_issuer_issues_to_the_writer`, 82.9 s). |
| OB-16 | met | `crates/roym_core/src/deal/transition/tests.rs` tests every `(state, event)` pair of `eep-issue`, `eep-return`, and agreement closure. |
| OB-17 | met | `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs` (197.1 s / 373.9 s) deposits and delivers demand via mailbox without prior conversation. |
| OB-18 | met | `demand/tests/issuer.rs` tests every coded decline reason (`eep-unknown`, `eep-expired`, `eep-closed`, `eep-claimed`, version mismatch, non-holder); `roym_eep_demand_e2e.rs` (133.8 s) tests person decline and quote answer. |
| OB-19 | met | `crates/roym_core/src/eep/requests/tests.rs` (`price_check_covers_models_variants_currency_and_commitments`), `roym_transaction/src/app/tests/eep/demand.rs`, `wallet.test.ts`, and `templates.test.ts`. |
| OB-20 | met | `claim/tests.rs` (`repeat_release_and_reclaim_rounds_behave_as_specified`), `roym_transaction/src/app/tests/eep/claim.rs`, and `roym_eep_return_e2e.rs` (`two_nodes_race_two_deals_for_one_eep`, 32.9 s). |
| OB-21 | met | `crates/roym_core/src/eep/resolve/tests.rs` (exhaustive table), `eep_return/tests/resolve.rs`, and `roym_eep_return_e2e.rs` (`two_nodes_redeem_and_close_the_eep`, 32.4 s). |
| OB-22 | met | `issue/tests.rs`, `roym_transaction/src/app/tests/eep.rs`, `resolve/tests.rs`, and `eep_return/tests/resolve.rs` restore card without signing duplicates. |
| OB-23 | met | `eep/requests/tests.rs`, `demand/tests/send.rs` (levels + `answered-late`), and Hub `wallet.test.ts` check every wording level. |
| OB-24 | met | `roym_eep_return_e2e.rs` (`two_nodes_set_off_two_eeps_in_one_step`, 36.3 s). |
| OB-25 | met | `eep/requests/tests.rs`, `split/tests.rs` (single write, repeat idempotency, `not-holder`, 16-part batch ack), and `roym_eep_split_e2e.rs` (`two_nodes_split_round_trip`, 192.5 s). |
| OB-26 | met | `holding_limit/tests.rs` (`limit_set_list_check_and_remove`), Hub `deals/eep_limit.test.ts`, and `roym_eep_issue_e2e.rs` (`both_nodes_state_the_same_position_after_an_issue`, 82.7 s). |
| OB-27 | met | `statement_part/tests.rs` (`outstanding_counts_live_versions_and_both_fork_versions`), Hub `wallet.test.ts`, and `roym_eep_issue_e2e.rs` (82.7 s). |
| OB-28 | met | `receive/tests.rs` (`a_compromised_version_counts_only_with_an_acknowledgement_before_the_revocation`), `records.rs`, and `revocation/tests.rs`. |
| OB-29 | met | `catch_up/tests.rs` tests rules 1 to 5, unknown anchor retry, and no-restore fast path; `roym_eep_split_e2e.rs` (`two_nodes_catch_up_restores_issued_eep_when_issuer_imports_older_bundle`, 50.4 s). |
| OB-30 | met | `fork/tests.rs` (`issuer_records_fork_on_mismatch_and_fork_proof_verifies_pairs`), `receive/tests.rs` (`receiving_conflicting_v2_records_a_fork_without_replacing_held`), and `catch_up/tests.rs`. |
| OB-31 | met | `wire/tests.rs` (`only_a_verified_caller_reaches_a_wire_method`, `the_other_local_methods_are_refused_off_the_node`) and `dual_build_parity/obligation.rs`. |
| OB-32 | met | `demand/tests/issuer.rs` verifies any verified caller can carry a holder-signed demand and answers go to `reply_to`. |
| OB-33 | met | `holdings/tests.rs`, `dual_build_parity/split.rs`, and `roym_eep_split_e2e.rs` (`two_nodes_holdings_restores_held_eeps_after_holder_wipe`, 133.4 s). |
| OB-34 | met | `eep/log/tests.rs`, `eeplog/tests.rs`, `resolve/tests.rs` (`a_superseded_return_logs_one_conflict`), and `backup/tests.rs`. |
| OB-35 | met | `statement_part/tests.rs`, `roym_transaction/src/app/tests/statement.rs`, `dual_build_parity/eep_log.rs`, `statement.test.ts`, and `roym_eep_issue_e2e.rs` (82.7 s). |
| OB-36 | met | `crates/roym_core/src/card.rs` (`the_ui_card_registry_matches_this_crate`) and `templates.test.ts` (`renderEep`). |
| OB-37 | met in part | `crates/roym_core/src/deal/tests/eep.rs` covers integer bounds, declared-value match, life bounds, and forbidden fields; a commitment's `eep` field carries no currency, so the currency clause is checked on the signed version against the commitment (`eep.rs`, `CurrencyMismatch`), tested in `crates/roym_core/src/eep/tests.rs` (`check_issued_version_refuses_each_wrong_fact`) and by the OB-14 tests. |
| OB-38 | met | `templates.test.ts` (`"a quote with an eep-issue commitment"`) checks the "not checked" warning when the receiving node has no checked offering. |
| OB-39 | met | `claim/tests.rs` (`claim_confirm_confirms_or_takes_new_round_after_free`), `eep/claim.rs`, and `commitment_failure_writer.rs`. |
| OB-40 | met | `roym_transaction/src/app/eep_return/tests/resolve.rs` (`a_counterparty_issuer_resolves_at_its_own_tick`). |
| OB-41 | met | `crates/roym_core/src/deal/tests.rs`, `roym_transaction/src/app/tests/cancel.rs`, and `roym_eep_return_e2e.rs` (`two_nodes_refuse_a_cancel_of_a_one_way_set_off`, 31.7 s). |
| OB-42 | met | `demand/tests/issuer.rs` (checks shape/EEP/holder before anchor reads, hourly 100-junk limit) and `eep/evidence/tests.rs`. |
| OB-43 | met | `wire/tests.rs` (`deliver_stores_an_extension_of_a_held_chain`, `deliver_drops_a_record_with_no_held_chain_without_reading_an_anchor`). Test cell fixes shortened name in S3. |
| OB-44 | met | `eep/requests/tests.rs` (`check_split_limits_covers_exponents_and_64_eep_cap` over exponents 0, 2, 3) and `split/tests.rs` (`split_decline_over_limit_names_the_limit`). |
| OB-45 | met in part | Service test `roym_transaction/src/app/eep_return/tests/resolve.rs` (`partial_redemption_issues_the_change_and_closes_the_return`) and Hub `quote_form.test.ts` pass; `roym_eep_issue_e2e.rs` and `roym_eep_return_e2e.rs` test issue and return in two-node separately, with no dedicated combined two-node partial-redemption test. |
| OB-46 | met | `roym_transaction/src/app/tests/eep/claim.rs` (`holder_refuses_to_sign_without_live_eep_and_reserves_nothing`) and `receive/tests.rs` (`held_check_verifies_latest_live_version_record_and_issuer`). |
| OB-47 | met | `eep/requests/tests.rs` (7-day `answer_by_secs`) and `demand/tests/send.rs` (`demand_send_refuses_expired_eep_and_enforces_open_demand_rule`). |
| OB-48 | met | `wire/tests.rs` (`one_version_and_one_full_acknowledge_call_fit_under_the_limit`, `a_request_over_the_limit_is_refused_and_the_boundary_is_exact`). |
| OB-49 | met in part | Service tests cover compromised-key countersigns for acknowledgements (`receive/tests.rs`) and declines (`demand/tests/issuer.rs`); `evidence.rs` implements the deposit-proof countersign check (service test added in S2). Hub `wallet/demands.ts` does not yet display compromised revocation on demands or declines (only `wallet.ts` shows `Revoked:` on EEP versions). |
| OB-50 | met | `auth_service_tests.rs`, `mailbox/src/caller/tests.rs`, `core/src/dht_registry/revocation/tests.rs`, `router/src/handshake/tests.rs`, `on_behalf.rs`, `proxy/tests/mailbox.rs`, `mailbox_pull/tests/messages.rs`, and `signed_record/src/revocation/tests.rs`. |
| OB-51 | met | `proxy_outbox/queued_status/tests.rs`, `router/src/proxy/tests/tracked.rs`, `tracked_retry.rs`, `tests_queued.rs`, `dual_build_parity/queued.rs`, `mailbox_tracked_e2e.rs` (80.3 s), and `drive/tests.rs`. |
| OB-52 | met | `roym_transaction/src/app/tests/eep/claim.rs` (`refused_confirm_of_another_hold_releases_claim_with_deal_ended`). |
| OB-53 | met | `catch_up/tests.rs` (`acknowledge_catches_up_before_eep_unknown`, `demand_catches_up_before_not_holder_and_retries_unknown_anchor`) and shared `admit_request` path for `split`. |
| OB-54 | met | `demand/tests/issuer.rs` (`stored_mailbox_time_accepts_demand_collected_after_expiry_or_answer_by`). |
| OB-55 | met | `crates/roym_core/src/eep/evidence/tests.rs` covers every record type of the deposit-proof table, and `crates/roym_obligation/src/app/evidence/tests.rs` tests `evidence.verify` row mismatch. |
| OB-56 | met | `crates/mailbox_format/src/proof/tests/revocation.rs` covers retired, compromised vs stored time, and another master's anchor. |
| OB-57 | met | `limits/tests.rs` (`a_caller_is_refused_after_sixty_calls_in_its_slot`, `two_callers_in_one_slot_share_the_sixty`). |
| OB-58 | met | `holdings/tests.rs` (`holdings_returns_only_latest_live_versions_in_batches_and_enforces_hourly_and_holder_rules`). |
| OB-59 | met | `demand/tests/issuer.rs` (`coded_declines_queue_to_reply_to_and_respect_daily_cap`) and `limits/tests.rs` test 5 coded declines per day bucket and overflow direct reply. |
| OB-60 | met | Replaced by E4b (`OB-17`, `OB-25`, `OB-33`); `not-built` answer and test were removed as planned. Test cell updated in S3. |
| OB-61 | met | `core/src/dht_registry/tests.rs`, `apps/roymctl/tests/identity_revoke_key.rs`, and `crates/substrate/tests/revoke_key_e2e.rs` (8.9 s). |
| OB-62 | met | `drive/tests.rs` (`drive_frees_unconfirmed_claims_after_quote_expiry_plus_thirty_days`) and `roym_transaction/src/app/tests/eep/claim.rs` (30-day hold, competing claim refusal, `not-formed` immediate release). |
| OB-63 | met | `mailbox_pull/tests/messages.rs`, `tests_services.rs`, `dual_build_parity/delivery.rs`, and `roym_core/src/testing/tests.rs`. |
| OB-64 | met | `drive/tests.rs` (`the_drive_deletes_old_counter_rows_and_stops_at_five_hundred`). |
| OB-65 | met | `limits/tests.rs` (`ten_thousand_callers_keep_at_most_one_slot_row_each_and_a_new_one_is_accepted`, `two_callers_in_one_slot_share_the_sixty`). |
| OB-66 | met | `drive/tests/cleanup.rs` and `backup/tests.rs` (`the_bundle_carries_the_log_and_rebuilds_gc_entries`). |
| OB-67 | met | `app_orchestration/src/compiler/tests/member_settings.rs`, `app_supervisor/src/service/tests/member_settings.rs`, and `apps/roymctl/src/commands/app/tests/settings.rs`. |
| OB-68 | met in part | `roym_eep_demand_e2e.rs` (`a_demand_waits_for_an_offline_issuer_and_arrives_when_it_returns`, 375.7 s) proves retry past budget until issuer returns; the never-returns 7-day timeout and `"could not reach the issuer"` level are tested in `tracked_retry.rs`, `eep/requests/tests.rs`, and `demand/tests/send.rs` (no 7-day two-node run). |
| OB-69 | met | `proxy/tests/tracked.rs`, `net_iroh/tests.rs`, `drive/tests.rs`, `wallet.test.ts` (wallet + demand warning), and `roym_eep_demand_mailbox_e2e.rs`. |
| OB-70 | met | `evidence/tests.rs`, `demand/tests/send.rs`, `eep/requests/tests.rs`, and `roym_eep_demand_mailbox_e2e.rs` (197.1 s / 373.9 s). Note the second three-node test checks `stored_proof && !direct_delivered`, while service and unit tests verify the `"stored-never-collected"` level. |
| OB-71 | met | `eep/tests.rs`, `issue/tests.rs`, `deal/tests/eep.rs`, `templates.test.ts` (`a quote with an eep-issue commitment`), `quote_terms.test.ts`, and `wallet.test.ts`. |

## Pass 3 Results: `roym-value-exchange` (M08E subset)

| Row | Result | Evidence |
| --- | --- | --- |
| VX-13 | met | `issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`) and `roym_transaction/src/app/tests/eep/filing.rs`. |
| VX-14 | met | `issue/tests.rs` (`an_offering_with_no_price_offers_no_currency`) and `deal/tests/eep.rs` (`the_face_value_is_one_to_ten_to_the_fifteen`). |
| VX-15 | met in part | With a mailbox: `roym_eep_demand_mailbox_e2e.rs` (197.1 s / 373.9 s). Without a mailbox (`obligation` OQ 13): weaker form requiring both nodes online before expiry (`roym_eep_demand_e2e.rs`, 375.7 s); no change planned. |
| VX-16 | met in part | Built as a visible warning (`"above the listed price"`) that never blocks signing (`eep/requests/tests.rs`, `roym_eep_demand_e2e.rs`, `templates.test.ts`), weaker than `"at no more than"` in the row text; Deviation noted in `roym-value-exchange` in S4. |
| VX-17 | met in part | Claim locking and reinstatement on unconfirmed, unclaimed delivery (option A, OQ 3) tested in `claim/tests.rs`, `eep/resolve/tests.rs`, and `roym_eep_return_e2e.rs` (32.4 s / 32.9 s). Option C (contesting a false claim) is `later` in M08G. |
| VX-18 | met | `eep/requests/tests.rs`, `split/tests.rs`, and `roym_eep_split_e2e.rs` (`two_nodes_split_round_trip`, 192.5 s). |
| VX-19 | met | `holding_limit/tests.rs`, Hub `deals/eep_limit.test.ts`, and `roym_eep_issue_e2e.rs` (82.7 s). |
| VX-20 | met | `roym_eep_return_e2e.rs` (`two_nodes_set_off_two_eeps_in_one_step`, 36.3 s) and `quote_form.test.ts`. |
| VX-21 | met | `eep/tests.rs` (`a_version_signed_inside_an_expired_certificate_still_verifies`) and `templates.test.ts` (`renderEep`). |
| VX-22 | met | `crates/signed_record/src/revocation/tests.rs` checks the rule; `obligation` passes a revocation source for `OB-4`, `OB-28`, and `OB-49` (other Roym services stay `EmptyRevocations` per OQ 12; Test cell fixed in S4). |
| VX-23 | met | `catch_up/tests.rs` and `roym_eep_split_e2e.rs` (`two_nodes_catch_up_restores_issued_eep_when_issuer_imports_older_bundle`, 50.4 s). |
| VX-24 | met in part | Fork proof, detection, and keeping both versions valid claims pass in `fork/tests.rs`, `receive/tests.rs`, and `catch_up/tests.rs`. Settling a fork is `later` in M08H. |
| VX-45 | met | `eep/log/tests.rs`, `eeplog/tests.rs`, `resolve/tests.rs`, and `dual_build_parity/eep_log.rs` cover EEP events without blocking the deal path. |
| VX-46 | met | `statement_part/tests.rs`, `roym_transaction/src/app/tests/statement.rs`, `dual_build_parity/eep_log.rs`, and `roym_eep_issue_e2e.rs` (82.7 s) cover the EEP section of the statement. |
| VX-49 | met | `stored/tests.rs`, `proof/tests.rs`, `service/tests/stored.rs`, and `mailbox_service_e2e.rs` (5.6 s / 5.2 s). |
| VX-50 | met | `eep/tests.rs`, `eep.rs` (`EEP_SENTENCE_V1_ID`), and `templates.test.ts` (`renderEep`, `a quote with an eep-issue commitment`). |

## Pass 3 Results: `roym-agreements` (M08E subset)

| Row | Result | Evidence |
| --- | --- | --- |
| AG-2 (EEP kinds) | met (gap fixed in S2 by `either_party_can_give_each_eep_kind` in `deal/tests/eep.rs`) | `either_party_can_give_each_eep_kind` covers both `QuoteAuthor` and `Counterparty` for `eep-issue` and `eep-return`, and `deal/tests.rs` covers the M08C kinds. Two-node `roym_eep_issue_e2e.rs` covers both givers issuing. |
| AG-4 (EEP kinds) | met | `crates/roym_core/src/deal/tests/eep.rs` and `roym_eep_issue_e2e.rs` (`the_writer_issuer_issues_to_the_counterparty`, 27.2 s; `the_counterparty_issuer_issues_to_the_writer`, 82.9 s); `eep-transfer` remains for M08H. Test cell updated in S4. |
| AG-6 (EEP kinds) | met | `crates/roym_core/src/deal/transition/tests.rs` (`eep_issue_table_covers_every_state_and_event`, `eep_return_table_covers_every_state_and_event`, `the_old_tables_refuse_an_eep_version`, `progress_applies_an_eep_version_and_closes_when_every_commitment_is_final`). Test cell updated in S4. |
| AG-24 | met | `issue/tests.rs`, `roym_transaction/src/app/tests/eep/filing.rs`, and `templates.test.ts`. Note Test cell wording uses `published` where `intent_ops` / `catalog` stores `active` (fixed in S4). |
| AG-25 | met | `issue/tests.rs` (`can_issue_refuses_no_offering_then_another_currency_then_allows`, `an_offering_with_no_price_offers_no_currency`) and `deal/tests/eep.rs`. |
| AG-26 | later | Built in M08H (EEP transfers). |
| AG-30 | met | `statement/tests.rs`, `roym_transaction/src/app/tests/statement.rs`, `statement_part/tests.rs`, `dual_build_parity/statement.rs`, `dual_build_parity/eep_log.rs`, and `roym_eep_issue_e2e.rs` (82.7 s). |

## Already-Current Living Docs Checked

- [AGENTS.md](../../../../AGENTS.md#L264): Roym architecture paragraph already names `obligation` and all its E4c methods.
- [docs/system-requirements-spec.md](../../../system-requirements-spec.md#L857) and [:1103](../../../system-requirements-spec.md#L1103): `[PLT-ASY]` and `[PLT-MSG]` already describe the mailbox `stored` receipt and tracked delivery status reads.
- [docs/system-architecture.md](../../../system-architecture.md#L1162) and [:2127](../../../system-architecture.md#L2127): mailbox `stored` signature and `delivery` receipt are already current (only retry-later `-32089` and `[APP-ESC]`/coin note remain for S5).
- [docs/roym-integrated-experience-spec.md](../../../roym-integrated-experience-spec.md#L825): section 6.13 already covers revocation checks on EEPs (S5 updates `Obligation` row methods and section 6.13 card cause text to match `en.ftl`).
