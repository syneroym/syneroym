# M08E slice E4b — review

*Reader: the developer who fixes the E4b plan and carries out E4b, and the project owner. This file holds the review findings for slice E4b (Requests over the wire). Plan review findings are P1, P2, …. Code review findings are R1, R2, …. Ids are never renumbered. Every item has a status: `Open`, `Fixed (<sha>)`, `Rejected: <reason>` or `Deferred: <backlog link>`.*

## Plan review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-12

Plan reviewed: [slice-e4b-implementation-plan.md](slice-e4b-implementation-plan.md) (written by Claude Opus 5.5), on branch `feat/m08e-e4b-wire-requests` at `f710a3a4`. The plan's base is `main` at `ca4bfbf0` (the merge of E4a). `git pull` said "Already up to date".
Checkout: the main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree.
The prompt named the reviewer "Claude Sonnet 5.5". This session ran on Claude Opus 5.5, the same model as the plan's author, so the title names the real tool.
This is round 1, so there are no earlier items to re-check.

**Change docs.** The prompt lists `roym-obligations` and `roym-value-exchange`. [task.md](task.md), E4b, names the same two. Nothing is missing. The split in the plan is right: every OB row and every design change (Deviations) belongs to the obligations doc; VX-15, VX-16, VX-18, VX-23 and VX-24 only get Test cells in the value exchange doc. `Answers::Demand` is an agreements-doc term, but the obligations doc already records it in its Deviations (OB doc:1401), so the agreements doc needs no row.

**Summary:** 0 blocker, 5 major, 13 minor (P1 to P18). All 18 fixed in `957f4749` by Gemini 4 Hydrogen on 2026-12-12 (**0 open**).

### What was checked and found correct

- **File and line links.** I checked about 45 links against the code: `proof.rs:97`, `types.rs:169`, `xtask main.rs:186`, `dual_build.rs:13` and `:35`, `dispatch.rs:93`, `message.rs:226`/`:238`, `outbox_forwarding.rs:272`, `proxy_outbox.rs:116`, `limits.rs:22`/`:130`, `node-boot.ts:265`, `drive.rs:57`/`:189`, `eep.rs:651`, `quote_ops.rs:45`/`:173`/`:489`/`:650`, `cards.rs:128`/`:179`, `transaction.rs:325`, `method/obligation.rs:283`/`:334`, `wire.rs:65`/`:139`, `receive.rs`, `roym.rs:483`/`:642`, `revocation.rs:248`/`:263`, `record.rs:19`, `deal.rs:214`, `backup.rs:426`, `as_listed.rs:95`/`:141`, `admit.rs:74`, catalog `api.rs:50`, `backup.rs:127`/`:158`/`:201` (obligation), `offering_page.ts:295`, `form.ts:303`, `contract.rs:71`, the parity test at `obligation.rs:163`, and the backlog rows at `deferred-backlog.md:351` to `:366`. All point at what the plan says, give or take one line. Two misses are in P9 and P11.
- **The points of section 2.2.** Point 1 (the cleanup uses one hour bucket for every counter), point 2 (`read_held` reads only `held`), point 3 (`check_ack` compares the payload's `issuer_did`, which a decline does not have), point 4 (`quote.set` needs a stored enquiry), point 5 (`acknowledge` ignores `versions`), point 7 (`RoymNode` deploys with empty mailbox maps), point 8 (no `binding` in `DepositProof`), point 9 (private `Countersign` fields, one constructor) and point 11 (22 methods in `contract.rs`) are all true on `main`.
- **The S0 check of D-E4b-2, done now.** A guest `Err(String)` from `invoke` on the wire path becomes an `anyhow` error in `wasm_results_to_json` (`conversions.rs:463`), and `dispatch.rs` answers it as JSON-RPC `-32603`. The native shim answers `RpcError::InternalError`, also `-32603` (`rpc/src/lib.rs:86`). The router reads both as `ProxyError::Callee`, and `disposition_of` reads `-32603` as `Terminal`. So Q3 (a) does not hit the "stop" case of S0. On the mailbox path, the puller acks an unsigned `rejected(call_failed)`, the sender's `judge` answers `Retry` and keeps the receipt in the proof (`poll.rs:115`), the outbox goes back to direct attempts, and the receiver's fence replays the error, so the call ends `rejected { call_failed, unsigned }`. That is the level "stored, the issuer's service answered with an error". (P1 and P2 are about what this costs.)
- **OB-54 and expired records.** `records::verify_with_revocations` already verifies with `allowing_expired()` (`records.rs:29`). So a demand or version whose envelope expired between the stored time and the collection is not refused as junk, and step 6 can apply the stored-time rules.
- **Security of the new local methods.** `demand.send`, `.get`, `.list`, `.decline`, `.answered` and `evidence.verify` are not in `WIRE_REACHABLE`, so `admit::require_internal` keeps them local. The wire table keeps its five rows. A coded decline is signed only for the verified holder of a known version, and it is capped. Nothing a stranger sends makes the issuer sign. `reply_to` comes from the holder-signed demand, as OB-32 says.
- **Both builds.** All new service code is in `roym_core`, `roym_obligation` and `roym_transaction`, one source for both builds. The new host function goes into both hosts and `TestHost`, with a parity test (T11). The native host already calls the sandbox's `HostState` for `revocations`, so one implementation serves both builds (see P11 for the crate).
- **Size rules.** The near-limit table matches `wc -l`: `eep.rs` 678, `quote_ops.rs` 673, `cards.rs` 193, `receive.rs` 288, `drive.rs` 333, `form.ts` 835. The moves keep every Rust file under 800, except one test helper the table misses (P15).
- **Behaviour-change audit.** T1 to T19 cover every wire and behaviour change I found, with the gaps named in P3, P4 and P8.
- **"How this is shown to an end user".** Present, 6 plain bullets, a part 2 sentence, and three developer commands. It does not invent a story.
- **Backlog, living docs, exit criteria.** Sections 8, 9 and 10 are present and follow AGENTS.md. One backlog row repeats an existing row (P17).

### The extra points of the prompt

The focus is "none". I spent most of the time on what the plan does not cover: what the router's call fence does with an error answer (P1, P2), the issuer's `acknowledge` handler (P3), the issuer's own sends (P4), the cost of catch-up for a stranger (P5), what a substrate test can wait for (P6), and the quote path on both nodes (P7 to P10).

### Owner questions: reviewer view

I give a view only. The owner decides.

- **Q1, one PR or two: (a), two PRs.** The cut is clean. Part 1 is already larger than E4a, and P1 shows that part 2 has an open design point of its own.
- **Q2, where the proof is checked: (a), the host function.** It adds no crypto to any component, and it reuses the revocation reader. Fix the crate and the async reader first (P11).
- **Q3, a wire refusal: (a) is right for part 1, but neither (a) nor (b) works as written for part 2.** The router's fence records every callee error under the idempotency key and replays it (`call_dedup.rs:125`). So an error answer is final for that key, whatever its code, and a retry code (b) is replayed from the fence too. D-E4b-14's `retry-later` then never retries (P1). I suggest (a) now, plus one small router change in E4b2: a reserved "retry later" code that the fence releases (does not record) and `disposition_of` reads as `Retry`.
- **Q4, the size limit: (a), per slice.** It is what task.md says, and E4a already used a per-slice base (15% of 902,276, E3b's "after"). But the numbers in the plan's (b) are wrong (P16). Per-slice compounding lets `obligation` grow by about 50% across E4b1, E4b2 and E4c. The owner may want one ceiling for the rest of M08E.
- **Q5, where a demand starts: (a), the offering page.** It reuses the verified envelope and the variant choice, and it adds no record field.
- **Q6, the demo: (a), both nodes online.** But this changes an answer the owner already gave (task.md section 6, question 3: "E4b adds the demand to an offline issuer. **Answer:** accepted"). Record the change in task.md section 6 too, not only in the Demo line and the Deviations.
- **Q7, the probe: (a).** Without it, OB-69's demand-screen warning almost never shows between two online nodes.
- **Q8, a new issuer address after a restore: (a).** A version per live EEP with a new cause is too much for a case no M08E test can set up.

**Owner answers (2026-12-12).** The owner accepted the view above for each question: Q1 (a); Q2 (a), with the fixes of P11; Q3 (a) for part 1, and in E4b2 a reserved "retry later" code that the fence releases and `disposition_of` reads as `Retry` (P1); Q4 (a), per slice, with no extra ceiling; Q5 (a); Q6 (a), also recorded in [task.md](task.md) section 6; Q7 (a); Q8 (a). The plan's status line records the same.

### Findings

#### P1 — major — An error answer is final in the router's fence, so `retry-later` and `rate-limited` can never be retried

*Where:* Q3, D-E4b-2, D-E4b-14 rule 4, section 8 (the new "rate-limited" row).

*Problem:* `CallDedupGuard::settle` records every `ProxyError::Callee` as `FirstOutcome::CalleeError` under the call's idempotency key (`crates/router/src/call_dedup.rs:125`). A later call with the same key gets the stored error back, without running. `disposition_of` reads a callee error as `Terminal`, so the outbox does not retry it either. D-E4b-14 says that, for an unreadable anchor, "the call answers an error only (`retry-later`) … and the holder's node sends again by its own retry (the demand's outbox row; an acknowledgement's outbox row)". With Q3 (a), that retry never happens: the outbox stops, and a re-send of the same `out:` row has the same key and gets the stored error. Q3 (b) as written does not help: a retry code is still a callee error, so the fence still records and replays it. The plan's Q3 text also says "a person can send the demand again". That works only because a new demand has a new record id, so a new key. An acknowledgement or a split request has no such way back.

*Failure case:* After a known restore, the issuer's anchor read times out while a holder's acknowledgement with a newer version arrives. The issuer answers `retry-later`. The holder's acknowledgement ends `call-failed` and is never sent again. Catch-up for that EEP does not happen until the holder makes a new record.

*Fix:* Decide this before E4b2, and write it in the plan. My suggestion: in E4b2, add one reserved RPC code (for example `CALL_RETRY_LATER_RPC_CODE`). `settle` releases the claim for it (as for `precedes_execution`), and `disposition_of` reads it as `Retry`. `handle_wire_invoke` maps `retry-later` and `rate-limited` to that code. Add a router test: the same key runs again after a "retry later" answer. Until then, D-E4b-14 must not say that the holder's own retry sends it again. In part 1 only `rate-limited` is affected; keep the section 8 row for it, and say there that the fence makes the refusal final for that key.

*Status:* Fixed (957f4749)

#### P2 — minor — The two builds do not answer a wire refusal with the same error

*Where:* D-E4b-2, T7, T8, T3.

*Problem:* On the WASM path, `execute_wasm_json_from_wire` turns a guest `Err(s)` into `anyhow!("component returned error: {}", val_to_json(err))` (`crates/sandbox_wasm/src/conversions.rs:463`). `dispatch.rs:299` then answers `-32603` with that text, logs it at `error!` ("WASM execution error") and counts `substrate.request.errors`. The native shim answers `RpcError::InternalError(e)` with the raw string (`crates/roym_obligation/src/native.rs:46`). So the two messages differ, and the envelope's `error.data` is lost on both. T8 expects "the same `Err` in both builds". Also the parity helper `wire_invoke_with` calls `.expect("wasm wire invoke")` (`dual_build_parity/fixtures.rs:542`), so it panics on the new `Err`. Every junk call to an issuer now writes an error-level log line and an error metric. The sender's status read keeps only `call_failed`, so the holder's Hub can never show which refusal it was (`eep-unknown`, the decline cap or `rate-limited`).

*Failure case:* T8 fails on the message text, or the fixture panics. A flood of 100 junk calls an hour fills the issuer's error log.

*Fix:* In D-E4b-2, write the real shape: both builds answer code `-32603`; T8 compares the code and the refusal code parsed from the message, not the whole message (or the WASM wrapper text is normalised in the test); `wire_invoke_with` gets an `Err` arm. Decide whether a guest refusal should log at `error!`; if not, say where the level changes. Write in the Deviations that the holder sees only "the issuer's service answered with an error", never the refusal code.

*Status:* Fixed (957f4749)

#### P3 — major — The issuer refuses the holder's acknowledgement of a decline as junk

*Where:* D-E4b-1 (`check_ack`), D-E4b-5, T2, T26; `crates/roym_obligation/src/app/wire.rs:51`.

*Problem:* `accept_acknowledgement` always reads `ver:<eep_id>:<version>` and runs `check_ack(&ack, &stored_version)`. `check_ack` requires `payload.acknowledges == acknowledged.record_id` and `payload.record_type == acknowledged.record_type`. For an acknowledgement of a decline, `acknowledges` is the decline's record id and the type is `eep-decline`, so the check fails and the handler answers junk `not-holder` (and counts it). The plan changes `check_ack` (T2) and makes the holder sign and send the acknowledgement (D-E4b-5), but it never changes the issuer's handler. The decline row is keyed `decline:<demand record id>`, so the issuer cannot even find it by the decline's record id with one keyed read.

*Failure case:* Every person's or coded decline gets an acknowledgement that the issuer refuses. Each one takes a slot of the node-wide junk limit (100 an hour). With Q3 (a), each ends `call-failed` on the holder. The decline never gets the holder's acknowledgement as its countersign (the countersign table, OB doc:801), so OB-49's decline part is unmet.

*Fix:* In D-E4b-5, store one more row in the decline's `create`: `declrec:<decline record id>` → the demand record id (or key the decline row by its own record id and keep a `decline:<demand id>` pointer). In `accept_acknowledgement`, branch on the acknowledgement's `record_type` before the version lookup: for `eep-decline`, read the decline through that row, verify the stored decline, run `check_ack` against it, and store `ackin:` as today. Add to T26: the issuer stores the decline's acknowledgement, with no junk count. Add the handler change to the behaviour-change audit (T2 or a new row).

*Status:* Fixed (957f4749)

#### P4 — major — Nothing polls the issuer's own sends, so the issuer keeps no proof of its declines

*Where:* D-E4b-3 (`poll_demands`), D-E4b-5, D-E4b-9, T9, T18; OB-51.

*Problem:* OB-51 says "`obligation` reads, for each queued call, its delivery state and, for a deposit, its deposit proof … It copies the proof into its own data on the first read". The plan polls only `ack:` rows and holder demand rows. The issuer's declines (and in part 2, the split answers and the holdings answers) go out through the new issuer-side outbox, with "deposit first", but no code ever reads their status. The router keeps status rows only for the outbox row's life plus 14 days, so those proofs are lost. The countersign table lists a deposit proof as a countersign for declines (OB doc:802). The decline row of `check_record` (D-E4b-8) can only check a proof that someone kept.

*Failure case:* An issuer declines a demand on day 2. The holder later claims "no answer". The issuer has no stored receipt or deposit proof to show that its decline reached the holder's mailbox before `answer_by_secs`. A decline signed with a key later revoked as `compromised` has no third-party countersign on the issuer's side.

*Fix:* Give `DeclineRow` (and the part 2 answer rows) a `send: SendState`, as the plan does for demands. Poll them in the same bounded pass as acks and demands, through the `outbox` index or a `decline:` read. Add a case to T18: polling a decline copies its proof. Show the decline's delivery state on "Requests to answer". If the owner prefers to defer this, add a backlog row and a Deviation against OB-51.

*Status:* Fixed (957f4749)

#### P5 — major — Catch-up scans all of `eeps` for any stranger's call

*Where:* D-E4b-4 step 3, D-E4b-13 step 1, D-E4b-14 (part 2); `crates/roym_obligation/src/app/backup.rs:201`.

*Problem:* `latest_restore` reads every row of `eeps` with `paging::query_all_with_ids` and keeps the highest `restore:<n>`. D-E4b-14 runs it for every call that names an EEP the node does not know, and that call comes before any junk count (step 3, "None: in part 2, catch-up runs here"). `eeps` holds every version, claim, acknowledgement, demand, decline and `out:`/`sent:` row of the issuer, so it is the largest collection. This is the same kind of finding as E0 R3 and E3 R2 (expensive work before cheap checks), which section 7.3 says the plan avoids.

*Failure case:* A stranger sends 100 demands an hour with random `eep_id`s. Each one makes the issuer read its whole `eeps` collection before it answers `eep-unknown`.

*Fix:* Keep the latest restore in one fixed key, for example `restore:latest` in `settings`, written by `record_restore` beside `restore:<n>`. Catch-up then costs one keyed read when there is no known restore. When catch-up refuses an unknown EEP, count the call as junk, so the 100-an-hour limit bounds the rest (rule 1's signature check and rule 4's anchor read). Add a test: an unknown EEP with no restore row reads no row but the fixed key.

*Status:* Fixed (957f4749)

#### P6 — major — Substrate tests cannot reach `answer_by_secs`, so T36 and T38 cannot be written as planned

*Where:* T36, T38, section 1 "How a developer can see it work", exit criterion 1 (OB-68, OB-70).

*Problem:* `answer_by_secs` is fixed at `issued_at_secs + 7 days`, and `check_demand` refuses any other value. A component's clock is `clock::now_secs()`, which "cannot be pinned from outside a component at all" (`crates/roym_core/src/clock.rs:7`). So in a substrate test a demand never becomes `unanswered`, and "retry until" keeps it `pending` for 7 days. T36's second case ("once not back, it ends 'could not reach the issuer'") and T38's "once with the issuer kept offline, `StoredNeverCollected`" both need the level, which the view derives only after `answer_by_secs` (D-E4b-3, "level … once `unanswered`").

*Failure case:* The implementer cannot write these two cases, or writes a test that waits for a state that never comes.

*Fix:* Let `demand.get` answer the evidence it holds at any time (the `DemandEvidence` fields, or a `level_so_far`), and show the level only after `answer_by_secs`. The substrate tests assert that evidence: for OB-68 "still pending, nothing delivered" after the attempt budget; for OB-70 "a stored proof, an `expired` receipt, then a direct delivery". The level itself stays covered by T5 (unit) and T19 (service, fixed clock). Write in the OB-68 and OB-70 Test cells which part each test proves.

*Status:* Fixed (957f4749)

#### P7 — minor — `demand.answered` writes the demand's id where the quote's id belongs

*Where:* D-E4b-6, `demand.answered`.

*Problem:* On the holder, the plan writes `answer = { kind: "quote", record_id: demand, … }`. `DemandAnswer.record_id` is meant to name the answer (D-E4b-3: "the decline" or the quote). The input `{ demand, issuer_did, intent_id, currency, issuer_given }` carries no quote record id, so `demand.get` cannot link the quote.

*Failure case:* "My requests" shows the demand as `quoted` but cannot open the quote that answered it.

*Fix:* Add `quote_record_id` to the input (both callers have it: `issue_quote`'s result and the card's `record_id`), and store it in `answer.record_id`. Record the extra field in the Deviations with `issuer_did`.

*Status:* Fixed (957f4749)

#### P8 — minor — The issuer's own quote card goes through the same filing, and the holder does not check `counterparty_did`

*Where:* D-E4b-6 "Filing on the holder"; `crates/roym_transaction/src/app/sync/cards.rs:79` (`file_quote_card`).

*Problem:* `file_quote_card` files outgoing cards too (`claim_card_record(…, row.direction == Direction::Outgoing, …)`). So the issuer's own node files its demand quote through the new demand arm. The plan describes only the holder's side. It also does not say what replaces the enquiry check `req_v.issuer == payload.counterparty_did` (`cards.rs:149`): for a demand, the holder must check that `counterparty_did` is its own person. And D-E4b-6 says a `demand.answered` fault in `quote.set` "is retried by … the next sync", which is only true through this outgoing filing.

*Failure case:* The implementer writes a holder-only arm. The issuer's own card filing then calls `demand.answered` as a "holder", gets `demand-unknown`, and refuses its own card. Or a quote with another `counterparty_did` is filed.

*Fix:* In D-E4b-6, write the demand arm for both directions: outgoing on the issuer (it calls `demand.answered`, which marks the issuer row `quoted`; this is the retry path), incoming on the holder (checks `counterparty_did` == this node's person, then `demand.answered`). Add both to T28.

*Status:* Fixed (957f4749)

#### P9 — minor — Two more places build `Answers::Enquiry`, and the Hub's revise path sends a demand id as an enquiry id

*Where:* D-E4b-6 table, D-E4b-11, T27, T42.

*Problem:* `IssueQuote` takes `enquiry_record_id` and builds `Answers::Enquiry` itself (`crates/roym_transaction/src/app/quote_ops/issue.rs:52`), so "`issue_quote` with `answers: Answers::Demand`" needs a change the table does not list. `resolve_quote_sequence` compares `prior.request_record_id` with `params.enquiry_record_id` (`quote_ops.rs:360`). In the Hub, revising a quote reads `answers.kind === "enquiry"` and otherwise sends `data.request_record_id` as `enquiry_record_id` (`crates/roym_web/ui/src/quote_form/form.ts:290`), which for a demand quote is the demand's id.

*Failure case:* Alice revises her demand quote (sequence 2) in the Hub. `quote.set` gets the demand id as `enquiry_record_id`, `load_verified_enquiry` finds nothing, and the revision fails.

*Fix:* Add `quote_ops/issue.rs:52` (`IssueQuote` takes `answers: Answers`) and `resolve_quote_sequence` to the table. In D-E4b-11, the quote form sends `demand: { record_id, conversation_id }` when the prior quote's `answers.kind` is `demand`. Add a revise case to T27 and T42.

*Status:* Fixed (957f4749)

#### P10 — minor — `quote.set` cannot check "the conversation's peer is the holder" as written

*Where:* D-E4b-6 `quote.set`.

*Problem:* The plan says the conversation's "peer must be the holder (`conversation` already answers the peer of a conversation id; read it the way `load_verified_enquiry` reads `req_payload.conversation`)". `load_verified_enquiry` reads the conversation id from the signed enquiry; it reads no peer. `conversation` has no method that returns a conversation's peer by id (`crates/roym_conversation/src/api.rs:28`), and a peer is a conversation address, not a person DID, so it cannot be compared with `holder_did`. The demand's `conversation_address` is the holder's own word, so a holder can name a third party's address, and the issuer's quote (which names the EEP and the holder) then goes to that third party.

*Failure case:* The implementer has no method to call. Or the check compares an address with a DID and always fails.

*Fix:* Drop `conversation_id` from `QuoteDemandRef`. `quote.set` calls `conversation.open { address: demand.conversation_address }` itself and uses the `conversation_id` it answers. Then the quote always goes to the address the holder signed. Write in point 2.2-10 that a wrong address can also send the issuer's quote to someone else, and that this is the holder's own choice.

*Status:* Fixed (957f4749)

#### P11 — minor — No host crate links `mailbox_format`, and the revocation reader is async

*Where:* D-E4b-8 "Host (both builds)", Q2 (a).

*Problem:* The plan puts the check "in a host-side crate that already links `syneroym-core` and `mailbox_format`". `crates/sandbox_wasm` and `crates/app_host_native` link `syneroym-core` but not `syneroym-mailbox-format`; only `core`, `router`, `mailbox`, `control_plane`, `sdk` and `substrate` do. `DepositProof::check` takes a sync `&dyn RevocationSource`, but the host's reader is async (`reader.read(&master).await`, `crates/sandbox_wasm/src/host_capabilities/capabilities_revocations.rs:16`). The check needs two anchors: the sender's master (sender key rule) and the destination (final receipt key).

*Failure case:* The implementer looks for a crate that does not exist, or passes the async reader where a sync source is needed.

*Fix:* Name the crate: `sandbox_wasm`, beside `capabilities_revocations.rs`, with a new dependency on `syneroym-mailbox-format` (its crypto is already in the tree through `syneroym-core`). The native host calls the same `HostState`, as it does for `revocations`. Before `check`, read both anchors and put them in an in-memory `RevocationSource`; an unreadable anchor gives `KeyCheck::Unknown`. The WIT doc comment says "up to two anchor reads".

*Status:* Fixed (957f4749)

#### P12 — minor — `Countersign::from_deposit` does not fail closed, and its witness is not fixed

*Where:* D-E4b-8 `Countersign::from_deposit`, `evidence.verify`.

*Problem:* `from_verified` returns `None` when the countersign's own revocation status is not `Good` ("a countersign is used only as evidence under attack, so it fails closed", `revocation.rs:259`). The planned `from_deposit(names_record_id, witness, at_secs, proof_id)` takes no status. The countersign table allows two witnesses: the mailbox's `stored` time and the receiver's signed `delivered` time. The `delivered` receipt's key can be `Unknown` (`CheckedFinal.key_status`). The plan builds the countersign "from the stored time" but does not say so in the constructor's contract.

*Failure case:* A later change builds the countersign from a `delivered` receipt whose key status is `Unknown`, and a compromised record verifies on a weaker witness than the rule allows.

*Fix:* Say in D-E4b-8 that `evidence.verify` uses the `stored` time with the mailbox DID as the witness. If the `delivered` time is ever used, it needs `key-status: good`. Give `from_deposit` a `witness_key_good: bool` (or take the checked facts) and return `None` when it is false, as `from_verified` does. Add that case to T13.

*Status:* Fixed (957f4749)

#### P13 — minor — The plan runs catch-up before the demand is verified; the obligations doc runs it after

*Where:* D-E4b-4 steps 3 and 4, D-E4b-13 step 1.

*Problem:* The obligations doc says the node "first verifies both together" (the version names the demand's target, it is signed by this node's person, the demand's signer is its `holder_did`), and "a demand that fails this verification gets an error in the direct reply only, before catch-up" (OB doc:450). The plan looks up the EEP (step 3, where part 2 runs catch-up) before it verifies (step 4). So in part 2, catch-up may store a version carried by a call whose demand is not signed by that version's holder. The plan does not list this as a Deviation.

*Failure case:* Anyone who holds a copy of an issuer-signed newer version (for example one the holder forwarded) can make the issuer run catch-up and store it, with a demand signed by another key.

*Fix:* Split step 4: verify both records and the signer rule first (no stored row needed), then look up the EEP or run catch-up, then compare the carried version byte for byte with the stored one. Or keep the plan's order and write it as a Deviation with the reason.

*Status:* Fixed (957f4749)

#### P14 — minor — Countersigns in `verify_eep` cost reads on every call, and OB-49's decline and acknowledgement parts have no builder

*Where:* D-E4b-8 "OB-28 and OB-49 in everyday verification", T32, T33.

*Problem:* `verify_eep` has 15 callers in `roym_obligation`. `Countersign::from_verified` needs each acknowledgement verified with a `Good` revocation status, so building the list on every call adds a read and a verify per acknowledgement on hot paths (claim, held-check, receive), only for a case that happens after a key compromise. OB-49 also names declines (countersigned by the holder's acknowledgement) and acknowledgements (countersigned by their deposit proof). The plan builds countersigns only for EEP versions, and T33 tests only a demand.

*Failure case:* Every `verify_eep` call does extra reads for nothing. A decline signed with a later-compromised issuer key shows "signed with a key revoked as compromised" on the holder even though the holder acknowledged it in time.

*Fix:* Verify first with no countersigns, and build the list only when the result is a `compromised` refusal. Add the decline case (the holder's own `ack:` of the decline, in `demand.get`) and the acknowledgement case (its kept deposit proof, through `evidence.verify`) to the plan and to T33.

*Status:* Fixed (957f4749)

#### P15 — minor — The `RoymNode` mailbox option does not fit in `common/roym.rs`

*Where:* S10, section 7.4.

*Problem:* `crates/substrate/tests/common/roym.rs` has 776 lines. S10 extends `RoymNode` with a mailbox option (credentials, mailbox node, child tokens). That passes the 800-line limit for test files, and the file is not in the section 7.4 table.

*Failure case:* `cargo xtask check-file-lengths` fails at S10.

*Fix:* Add the file to the 7.4 table, and put the mailbox option in a new sibling `common/roym_mailbox.rs` that reuses `mailbox_world.rs`'s builders.

*Status:* Fixed (957f4749)

#### P16 — minor — Q4 quotes the wrong base for reading (b)

*Where:* Q4.

*Problem:* Q4 (b) says the E4a review read the limit "as a total since E3a's first measure (899,039 bytes)". The E4a review's "under 5 KB left" is 135,341 − 130,438 = 4,903 bytes: the rest of E4a's own +15% of 902,276 (E3b's "after", status.md line 31). So E4a already used a per-slice base, and the cumulative reading's base is 902,276, not 899,039.

*Failure case:* The owner decides Q4 on numbers that do not match status.md.

*Fix:* Correct (b)'s base and its bytes. Add that E4a used a per-slice base too, which supports (a).

*Status:* Fixed (957f4749)

#### P17 — minor — A new backlog row repeats an existing one

*Where:* Section 8, the last "New" row.

*Problem:* "The issuer's quote for a demand does not check the held version against the demand at `quote.set`" is the same gap as the existing row "The issuer-writer does not check the counterparty's hold at `quote.set`" (`deferred-backlog.md:363`).

*Failure case:* Two rows track one gap, and one of them is left behind when it is fixed.

*Fix:* Extend the existing row with "also a quote that answers a demand" instead of adding a new one.

*Status:* Fixed (957f4749)

#### P18 — minor — The decline cap answers two different codes

*Where:* D-E4b-4 step 6.

*Problem:* The text says "Full: **error only** `decline-cap` (counted as junk? No: …; answer `rate-limited` without a junk count)". It names two codes and leaves a question in the plan. The Hub sentences (D-E4b-11) and T23 need one code.

*Failure case:* The implementer picks one, the Hub test picks the other.

*Fix:* Pick one code (I suggest `decline-cap`, because it says why), remove the question, and list it with the Hub sentences.

*Status:* Fixed (957f4749)

## Plan review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-12

Plan checked: [slice-e4b-implementation-plan.md](slice-e4b-implementation-plan.md) at `440058b6` (the fixes are in `957f4749`, written by Gemini 4 Hydrogen). Main checkout, branch `feat/m08e-e4b-wire-requests`; `git pull` said "Already up to date".

**Summary:** all 18 round 1 items are fixed as described; none goes back to Open. The fixes add 1 major and 2 minor new items (P19 to P21). All 3 fixed in `fa7f78c8` by Gemini 4 Hydrogen on 2026-12-13 (**0 open**).

### Round 1 fixes, checked

- **P1.** Fixed. Part 1 keeps `rate-limited` final for its key (T3, the backlog row, section 11 say so). S13 adds `CALL_RETRY_LATER_RPC_CODE`: `settle` releases it, `disposition_of` reads it as `Retry`, and T46 has a router test that the same key runs again. D-E4b-14 rule 4 now relies on it. Two details are left open; see P20.
- **P2.** Fixed. D-E4b-2 gives the real shape of both builds (`-32603`, different text, no `error.data`), `wire_invoke_with` gets an `Err` arm, and T8 compares the code and the refusal code. Keeping the `error!` log level is a stated choice with a reason (the slot and junk limits bound the rate). The Deviations say the holder never sees the refusal code.
- **P3.** Fixed. The decline's `create` writes `declrec:<decline record id>`, and `accept_acknowledgement` branches on `record_type` (D-E4b-5, T2 in the audit, T26). I checked that `AcknowledgedType::EepDecline` already exists (`eep.rs:620`) and that `ReceivedAckRow` carries `eep_id`, so the `ackin:` row works for both types.
- **P4.** Fixed. `DeclineRow` has a `SendState`; `outbox` gets `poll:` entries; the drive polls them in the same `MAX_POLLED` budget; import rebuilds them; T18 covers a decline; "Requests to answer" shows the send state. The write order of `poll:` is in P21.
- **P5.** Fixed. `restore:latest` in `settings` replaces the `eeps` scan, a missing key ends catch-up with no `eeps` read, and a refused unknown EEP counts as junk. T46 checks "no `eeps` scan".
- **P6.** Fixed. `demand.get` answers `evidence` at any time; T36 and T38 assert the evidence; the levels stay in T5 and T19; the OB-68 and OB-70 rows name which test proves which part.
- **P7.** Fixed. `quote_record_id` is in the input, stored in `answer.record_id`, linked from "My requests", and in the Deviations.
- **P8.** Fixed. The demand arm runs both directions, the holder checks `counterparty_did == owner`, and T28 covers both.
- **P9.** Fixed. `quote_ops/issue.rs:52` and `resolve_quote_sequence` are in the table, and the Hub revise path sends `demand` (D-E4b-11, T27, T42).
- **P10.** Fixed. `QuoteDemandRef` has only `record_id`; `quote.set` opens `demand.conversation_address` itself; point 2.2-10 names the third-party case.
- **P11.** Fixed. The host code is in `crates/sandbox_wasm` with a new `syneroym-mailbox-format` dependency; up to two anchors are read first into an in-memory source; the WIT comment says so.
- **P12.** Fixed. `from_deposit` takes `witness_key_good` and returns `Option`; `evidence.verify` uses the `stored` time with the mailbox as witness; T13 has the `None` case.
- **P13.** Fixed as asked: verification now runs before the EEP lookup and before catch-up, as the obligations doc says. But this order makes a stranger's call read anchors before any cheap check; see P19.
- **P14.** Fixed. Countersigns are built only after a `compromised` failure; the decline and acknowledgement cases have a builder and T33 tests all three. `ack:<version record id>` matches `store::ack_key(&verified.record_id)` (`receive.rs:197`).
- **P15.** Fixed. The mailbox option goes in `common/roym_mailbox.rs`; `roym.rs` is in the 7.4 table.
- **P16.** Fixed. Q4 (b) now uses 902,276 and 4,903 bytes, and the recommendation says E4a used a per-slice base.
- **P17.** Fixed. Section 8 extends the existing row.
- **P18.** Fixed. One code, `decline-cap`, with no junk count, a Hub sentence and a test (T43).

The owner answers are written under each question in section 2.1 and in the status line. They match round 1's record.

### New findings

#### P19 — major — The new step 3 reads anchors a stranger chooses before any cheap check

*Where:* D-E4b-4 step 3 (the fix of P13), D-E4b-13 step 1 (`admit_request`).

*Problem:* `records::verify_with_revocations` calls `revocations::load(host, masters, now)` before it checks any signature (`crates/roym_obligation/src/app/records.rs:28`), and `load` reads each master's anchor through the host (`crates/roym_core/src/revocations.rs:20`). Step 3 now runs that for the carried version and the demand (both masters) before the keyed `ver:` read of step 4. The only check before it is `issuer_did == me`, which the caller writes. The holder DID is the caller's choice too, and a fresh DID costs nothing, so the per-caller slot does not bound it. `take_junk` counts only after the work is done (`limits.rs:88`), so a full junk counter does not stop the reads either. Before the fix, the keyed `ver:` read came first, as the `acknowledge` path still does (`wire.rs:58`), so only a known EEP id led to anchor reads. This is the E0 R3 / E3 R2 kind of finding that section 7.3 says the plan avoids.

*Failure case:* A stranger sends demands with an unsigned or badly signed "version" that names this issuer and a new random holder DID each time. Each call makes the issuer read a new anchor (a registry or DHT read with its timeout) before the call is refused as junk.

*Fix:* Split step 3 in two. Step 3a: verify both signatures and the signer and shape rules with no revocation set (`record::verify_json` with `allowing_expired()` only, pure crypto), so a forged or mismatched pair is junk with no read. Step 4: the keyed `ver:` read, or catch-up for a candidate. Only then step 3b: verify again with `verify_with_revocations` (the anchors of this issuer and a holder the issuer knows, or of the catch-up candidate). The order still matches the doc, because the doc's "verifies both together" is the signature and signer check. Add a case to T20: a demand with a bad signature and an unknown holder DID reads no anchor (a `TestHost` counter on `revoked_keys`). Apply the same split in `admit_request`.

*Status:* Fixed (fa7f78c8)

#### P20 — minor — The retry-later code is not fully designed for the WASM build or the mailbox path

*Where:* D-E4b-2 "Part 1 vs part 2 for the call fence", S13.

*Problem:* Two parts are left as choices for the implementer. (1) On the WASM path, `dispatch.rs:302` answers every guest `Err` with `-32603`, so a guest cannot choose a code today. The plan says "WASM dispatch maps a tagged error prefix or code", which is two different designs. (The native shim can already use `RpcError::Custom(code, …)`, `crates/rpc/src/lib.rs:75`.) (2) On the mailbox path, `answer_receipt` turns every `DeferredOutcome::Failed` into an unsigned `rejected(call_failed)` and acks it (`crates/router/src/mailbox_pull/message.rs:238`). So the message leaves the mailbox, and the retry can only happen by a direct call, which needs both nodes online. For an issuer that is mostly offline, that is the case the mailbox was meant to cover.

*Failure case:* (1) The two builds answer `retry-later` with different codes, and only the native one retries. (2) An offline issuer collects a catch-up acknowledgement from its mailbox while its anchor is unreadable. The message is removed, and the holder's retries fail until both are online together.

*Fix:* (1) Pick one rule: `dispatch.rs` parses the guest's error text as the JSON-RPC response that `handle_wire_invoke` wrote, and uses its `code` only when it is `CALL_RETRY_LATER_RPC_CODE`; every other guest error stays `-32603`. Add a WASM case to T46 or T8. (2) In `answer_receipt`, answer `Handled::NoAck` for that code, so the message stays in the mailbox and the next pull runs it again (the fence released it). Add a mailbox-pull test.

*Status:* Fixed (fa7f78c8)

#### P21 — minor — `poll:` is written after the fence, so a fault can leave a sent decline that is never polled

*Where:* D-E4b-9 "Drive", D-E4b-13 step 4, D-E4b-16.

*Problem:* The drive writes the `sent:` marker, then `poll:<key>`, then deletes `pending:<key>`. If the run stops after `sent:` and before `poll:`, nothing points at the decline any more: `send_outbox` skips it (it has `sent:`), and only an import rebuilds `poll:`. E4a R10 and R11 were this kind of finding: an index row written after the row it points to. Also, D-E4b-13 step 4 leaves a choice open for the split answer: "`send: Vec<SendState>` or one `SendState` per `out:` row", while each `poll:` entry names one answer row and the split has two `out:` rows.

*Failure case:* A crash or a host fault between the `sent:` write and the `poll:` write. The decline goes out, but its deposit proof is never copied (the gap P4 closed).

*Fix:* Write `poll:<key>` before `sent:` (a `put`; a repeat is harmless), then `sent:`, then delete `pending:`. A `poll:` row whose call has no status yet is just polled again later. Or write `poll:` together with `pending:` at the start. For the split, pick one: one tracking row per `out:` row (for example `reqsend:<request>:<n>`), so each `poll:` entry names one `SendState`. Add the fault case to T15.

*Status:* Fixed (fa7f78c8)

## Plan review round 3 — Claude Opus 5.5 (Claude Code), 2026-12-13

Plan checked: [slice-e4b-implementation-plan.md](slice-e4b-implementation-plan.md) at `6246d8a1` (the fixes are in `fa7f78c8`, written by Gemini 4 Hydrogen). Main checkout, branch `feat/m08e-e4b-wire-requests`. Only P19 to P21 were open; I checked each fix against the code on the branch and looked for new problems in the changed text.

**Summary:** P19, P20 and P21 are fixed as described. No new findings. **0 open.**

### Round 2 fixes, checked

- **P19.** Fixed. D-E4b-4 now runs 3a (signatures, signer and shape rules with `record::verify_json` and `VerifyOptions::new(now).allowing_expired()`, no anchor reads), then 4 (keyed `ver:` read, or catch-up), then 3b (`verify_with_revocations`), then 5. The functions exist as named (`crates/signed_record/src/verify.rs:46`, `:77`, `:240`). An unknown EEP in part 1 and a missing `restore:latest` in part 2 reach no anchor read. `admit_request` (D-E4b-13) uses the same order. T20 counts `revoked_keys` calls on `TestHost`. On the catch-up path, catch-up can store the issuer's own version before 3b refuses the demand; that is harmless, because catch-up has its own anchor check (rule 4) and the version is the issuer's own record.
- **P20.** Fixed. One rule for each build: the native shim returns `RpcError::Custom(CALL_RETRY_LATER_RPC_CODE, …)` (`Custom` carries its code to the wire, `crates/rpc/src/lib.rs:87`); WASM dispatch removes the `component returned error: ` prefix and the JSON string quoting (`crates/sandbox_wasm/src/conversions.rs:463`) and takes the code only when it is the retry code. On the mailbox path, the deferred dispatch goes through the same fence (`crates/router/src/route_handler/deferred.rs:77`), and a released `Callee` error still reaches `answer_receipt` as `Failed { code }` (`deferred.rs:116`), so `Handled::NoAck` works: the message comes back after its visibility time (`mailbox_pull/message.rs:38`), and it does not block later messages. T46 covers the router, WASM and mailbox cases. One note for the implementer, not a finding: in `settle`, the release arm must be a guarded `ProxyError::Callee { code, .. } if *code == CALL_RETRY_LATER_RPC_CODE` placed before the `Callee` record arm (`call_dedup.rs:125`), and the code's doc comment should say that a service may answer it only when it made no lasting change.
- **P21.** Fixed. The drive writes `poll:` before `sent:`, then deletes `pending:`; the crash cases are described and T15 tests the fault after `sent:`. Split and holdings each have one `reqsend:`/`holdingsend:` row per `out:` row, so each `poll:` entry names one `SendState`. The split row count (24) is still far under 200. Import rebuilds all three kinds, and D-E4b-17 lists the new rows.
