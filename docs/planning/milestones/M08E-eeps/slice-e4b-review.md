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

## Code review round 1 — Claude Opus 5.5 (Claude Code), 2026-12-13

Reviewed: `git diff origin/main...HEAD` on `feat/m08e-e4b-wire-requests` at `0a8a6694` ([PR #432](https://github.com/syneroym/syneroym/pull/432)), part E4b1 only (steps S1 to S11). The code is by DeepSeek V4.1 Flash and Gemini 4 Hydrogen. Main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree; `git pull` said "Already up to date". This is the first code review round, so there are no earlier R items to re-check.

**CI.** Green at `0a8a6694`: [run 49092401499](https://github.com/syneroym/syneroym/actions/runs/49092401499) (Lints, Test 1/6 to 6/6, Playwright E2E, CLA). I ran no full suite. Targeted: `cargo nextest list` gives `syneroym-roym-obligation` 95, `syneroym-roym-core` 907, `syneroym-roym-transaction` 357 tests.

**Summary:** 0 blocker, 5 major, 6 minor (R1 to R11). All 11 fixed by DeepSeek V4.1 Flash in `cd40c662`, `9c24cef5`, `3d4096d4`, `43e04405` and `3c4f63c8` on 2026-12-13 (**0 open**).

### What was checked and found correct

- **The issuer's check order (D-E4b-4, P19).** `receive_demand` (`demand/issuer.rs:97`) runs: cheap parse, repeat (`dmd:` and `decline:`), pure-crypto verify of both records with `allowing_expired()` and the signer rule, the keyed `ver:` read through the `eep_id` index, then `verify_with_revocations` for both, the byte compare with the stored version, the stored time from `admit::delivery`, the coded checks in the plan's order, the open-demand check, and one `create`. A forged or mismatched pair and an unknown EEP are junk before any anchor read. The decline cap answers `decline-cap` with no junk count (`limits.rs`, `take_decline_day`). The decline goes to the demand's `reply_to`, never to the caller (OB-32).
- **Wire refusal (D-E4b-2).** `handle_wire_invoke` (`dual_build.rs`) parses once, marks only methods in `WIRE_REACHABLE`, and returns `Err(body)` for a wire error only. Both `guest.rs` and `native.rs` call it. No Roym service calls a wire method of `obligation` as a sibling, so no local caller changes behaviour. The parity test compares `-32603` and the inner code (`obligation.rs:175`).
- **Declines (D-E4b-5, P3, P4, P21).** `store_and_queue` writes `pending:` first, then one `create` of `decline:`, `declrec:` and `out:` in `eeps`; a clash deletes the orphan `pending:`. `accept_acknowledgement` branches on `record_type` and reads `declrec:` then `decline:`. The drive writes `poll:` before `sent:` and deletes `pending:` last (`drive.rs:258`); a missing status for a non-final row puts the row back to `pending:`. The holder's `deliver` arm checks `answers`, the signer, `holder_did`, `eep_id` and `version` against its own demand row, and the drive signs the acknowledgement (recorded in the Deviations).
- **Counters (D-E4b-10).** Day keys are `count:day:…`; the cleanup reads the window from the key; hour keys keep their names.
- **Router probe (S3, Q7 (a)).** The rehoming logic moved to `router/remote_call.rs` unchanged, and now carries the resolved record's mailbox fact; `record_direct` writes it with `COALESCE`, so `unknown` never overwrites a known value.
- **Host check (D-E4b-8, P11).** `capabilities_deposit_proofs.rs` verifies the receiver record's signature only (not its expiry), divides the pkarr time by 1,000,000, reads at most two anchors into an in-memory `RevocationSet`, and maps every `DepositProofError`. The native host calls the same `HostState` code, as `revocations` does. `Countersign::from_deposit` returns `None` when the witness key is not good.
- **Countersigns in verification (P14).** `verify_with_revocations` (`records.rs`) verifies with no countersigns first and reads stored acknowledgements only after a `KeyCompromised` refusal.
- **The quote that answers a demand (D-E4b-6, P8, P9, P10).** `quote.set` takes exactly one of `enquiry_record_id` and `demand` (`answers-missing` else), reads `demand.get` on the sibling, refuses a holder row, opens `demand.conversation_address` itself, and `resolve_quote_sequence` compares the prior quote with either id. The card arm runs in both directions and checks the quote issuer against the demand's issuer and `counterparty_did` against the demand's holder. A transport fault defers the card with `defer_or_refuse`. Auto-accept still runs only for `Answers::Enquiry`.
- **Access control.** The six new local methods are not in `WIRE_REACHABLE`; `demand.send`, `.get`, `.list`, `.decline` and `evidence.verify` are routed `MethodAuth::Owner`; `demand.answered` is unrouted. The wire table keeps its five rows.
- **Both builds.** All service code is in shared crates; the new host function is in both hosts, `TestHost` and the guest bindings, with a parity test (`app_host_native/tests/dual_build_parity/deposit_proofs.rs`) and the demand parity scenario (`roym_web/tests/dual_build_parity/demand.rs:124`).
- **Sizes and layout.** Every changed Rust file is under 800 lines (largest: `common/roym.rs` 795, `drive.rs` 716, `roym_flow.rs` 703). No `mod.rs`. No planning reference in code comments.
- **Backlog and living docs.** The rows of plan section 8 are moved or added. `AGENTS.md`, `system-architecture.md`, `developer-guide.md`, `system-requirements-spec.md`, `roym-integrated-experience-spec.md` and `traceability-matrix.md` describe the demand without claiming part 2. The value exchange doc gets only Test cells, as the plan says.
- **Not in scope.** `b71666cf` (`docs/ideas/`) is the owner's own commit; I did not review it.

### Findings

#### R1 — major — `evidence.verify` skips the signer rule when the binding is another version of the EEP

*Where:* `crates/roym_core/src/eep/evidence.rs:168` (demand), `:195` (split request), `:240` and `:259` (acknowledgement), at `0a8a6694`.

*Problem:* The OB doc's table (OB doc:681) says the signer of a demand, a split request and an acknowledgement is "the holder of the version R names". `check_record` takes any issuer-signed version of the same EEP as the binding. It checks the signer only `if ver.version == payload.version`. With a binding of another version, no signer check runs at all. It also never compares `binding.record_id` with the demand's `eep_record`. For an acknowledgement, the only signer check is `record.issuer == payload.holder_did`, a field the signer writes. The tests use only a binding of the same version (`evidence/tests.rs:177`), so nothing catches this.

*Failure case:* Mallory holds a copy of version 1 of Alice's EEP (for example from an earlier deal). Mallory signs a demand that names version 2, deposits it in Alice's mailbox (Alice's node refuses it later, but the mailbox signs `stored`), and gives a third party the proof with version 1 as the binding. `evidence.verify` answers success: "a mailbox stored a demand for this EEP" for a demand that no holder signed.

*Fix:* For `Demand` and `SplitRequest`, require `binding.record_id == payload.eep_record` (so the binding is the version R names), then always check `record.issuer == ver.holder_did`. For `Acknowledgement`, require `ver.version == payload.version` and `ver.holder_did == record.issuer` (and, for an acknowledgement of a version, `binding.record_id == payload.acknowledges`). Add one case per row to `evidence/tests.rs`: a binding of another version with a non-holder signer is refused. If the owner wants a looser binding, write it in the Deviations with the reason.

*Status:* Fixed (cd40c662). Proof: removing the `binding.record_id != payload.eep_record` check makes `check_record_demand_row_and_failures` fail; restored.

#### R2 — major — `obligation` is +584,223 bytes, so exit criterion 4 is not met

*Where:* status.md, "E4b part 1 component sizes"; plan section 7.4 and exit criterion 4.

*Problem:* The component grew from 1,032,714 to 1,616,937 bytes (+56.6%). The limit is +154,907 (+15%), and the plan's stop point is +120 KB. The PR records this and leaves it to the owner, but exit criterion 4 says the sizes are "inside their limits" for each PR. A first look at the cause: in the core module of `target/wasm32-wasip2/release/syneroym_roym_obligation.wasm` (extracted with `wasm-tools objdump` and `dd`), `twiggy top` shows one function of 137,249 bytes (8.6% of the module), and the next of 44,316. The build is stripped, so I could not name them. One very large function usually means many async method bodies inlined into one state machine (the `service_methods!` dispatch), not new logic. This is a guess I did not prove.

*Failure case:* E4b1 merges 4.7 times over its size budget, and E4b2 starts from a larger base with the same per-slice rule.

*Fix:* The owner decides before merge: accept a new ceiling and record it in task.md section 1, or shrink first. Before deciding, build `obligation` with symbols (for example `CARGO_PROFILE_RELEASE_STRIP=false`, `debug = 1`) and run `twiggy top` and `twiggy dominators` to name the large functions. If they are the dispatch future, boxing each method's future (as the issue and resolve passes already are) may remove most of the growth. Record the decision and the measured cause in status.md and the Deviations.

*Status:* Fixed (3c4f63c8). The owner accepted the ceiling after the measurement; boxing each dispatch future was tried and made the component 1,575 bytes larger.

#### R3 — major — The two-node OB-68 test does not keep the issuer offline past the attempt budget

*Where:* `crates/substrate/tests/roym_eep_demand_e2e.rs:132` to `:164`; plan T36; the OB-68 Test cell ("both cases").

*Problem:* OB-68 is about a demand that the outbox retries *past the attempt budget* until `answer_by_secs`. The test does not shorten the budget (T36 says "shorten the budget in the node config") and does not wait for it to pass. Its first wait checks `evidence.never_through == true`, but a fresh demand already reads that: `demand_evidence` sets it for state `sent` with no proof (`crates/roym_obligation/src/app/demand.rs:470`). So the wait passes on its first read, and the issuer is resumed at once. The "once not back" case is the same trivial read, not a demand that is still `pending` after the budget is spent.

*Failure case:* A change that makes the outbox give up after the attempt budget (`given-up`) for a demand still passes this test, because the issuer returns before the budget ends.

*Fix:* Give the holder a small attempt budget in the node config (or the test harness), keep the issuer stopped until the holder's queued status shows the budget spent (for example the attempt count, or a wall time past the budget), assert the demand is still `pending` with `never_through == true` and no proof, then resume the issuer and assert delivery. Keep the OB-68 Test cell in step with what the test proves.

*Status:* Fixed (43e04405). Proof: removing the retry extension from `settle_failed_delivery` makes the test fail after 375.4 s at "the issuer receives the demand after coming back"; restored.

#### R4 — major — The mailbox test never runs OB-70's "demand waiting in the dropped mailbox" path

*Where:* `crates/substrate/tests/roym_eep_demand_mailbox_e2e.rs:158` to `:183`; plan T38; the OB-70 Test cell.

*Problem:* OB-70 says "a demand that was waiting in the dropped mailbox gets an `expired` receipt, is retried directly until `answer_by_secs`, and when it gets through reads 'received by the issuer's node, no proof'", and, once with the issuer kept offline, "stored, never collected". In the test, the first demand is collected and declined before the mailbox is dropped. The direct delivery is a *new* demand sent after the drop, which was never deposited (`stored_proof == false`, line 182). So the evidence `stored_proof && direct_delivered` (the case T5 orders as `ReceivedNoProof`) never happens end to end, and no demand is left in a dropped mailbox with the issuer offline.

*Failure case:* A router change that drops the `expired` retry, or an `obligation` change that loses the kept proof when the call later goes direct, passes this test.

*Fix:* Deposit a second demand while the mailbox is live and the issuer is offline. Redeploy the issuer without its mailbox and keep it offline: assert the holder keeps the proof and the evidence reads `stored_proof == true`, `direct_delivered == false` (the "kept offline" case). Then bring the issuer online and assert `direct_delivered == true` and `stored_proof == true`. If the `expired` receipt cannot be reached in a test, say so in the OB-70 Test cell and add a backlog row.

*Status:* Fixed (43e04405). Proof: dropping the stored proof for a delivered call makes the test fail at "the retried demand goes direct and keeps its proof"; restored.

#### R5 — major — The holder records the quote answer before the quote card is stored

*Where:* `crates/roym_transaction/src/app/sync/cards/demand.rs:84` to `:117`; plan section 7.3, row "Ledger row before the effect".

*Problem:* The demand arm calls `obligation.demand.answered` (which writes the holder's `answer` and makes the demand not open) and only then `persist_verified_quote`. The plan says "the demand row's `answer` after the stored record". `store_received_quote` can still refuse a verified card, for example "a newer or equal version of this quote is already held here" (`quote_ops.rs:689`), and a store fault returns an error after the answer was written.

*Failure case:* A dishonest issuer first sends any quote with `quote_id` X, then a signed quote card that answers Bob's demand with the same `quote_id` X and an older `issued_at_secs`. The card verifies, `demand.answered` writes `answer = quote` on Bob's demand, and then `store_received_quote` refuses the card. Bob's demand reads `quoted`, links to a quote his node does not hold, is no longer open, and never shows "no answer" with its evidence level. The issuer has hidden a missed answer.

*Fix:* Persist first, and call `demand.answered` only when `row.verified` is true, then write `price_check` on the quote row. If a fault after the store must be retried, keep a small flag on the quote pointer that a later sync reads. Or keep the order and write it in the Deviations with the reason.

*Status:* Fixed (9c24cef5)

#### R6 — minor — A Deviation says the full demand parity is not written, but it is

*Where:* `docs/planning/changes/roym-obligations/change.md:1577`.

*Problem:* The bullet "The demand wire refusal is the only demand parity scenario for now … The full send, issuer handling and coded-decline parity is not written" is false at `0a8a6694`: `both_builds_send_and_handle_the_same_demand` (`crates/roym_web/tests/dual_build_parity/demand.rs:124`) runs `demand.send`, `demand.get`, the issuer's `obligation.demand` and a coded `offering-withdrawn` decline in both builds. status.md says the same ("the full demand parity").

*Failure case:* A reader of the change doc thinks T39 is still owed.

*Fix:* Delete the bullet, or rewrite it to say what the parity test covers.

*Status:* Fixed (3c4f63c8)

#### R7 — minor — No test shows that a refused demand ends `call-failed` on the holder

*Where:* plan D-E4b-2 ("one router-level test in the three-node file: a demand for an unknown EEP ends `rejected(call_failed)` on the holder"), T3, section 7.3 row 1; the backlog row "A refused wire call reads as `delivered`" moved to "Recently resolved".

*Problem:* T7 (unit) and T8 (parity, `-32603`) prove the service side. Nothing runs the whole path: neither `roym_eep_demand_e2e.rs` nor `roym_eep_demand_mailbox_e2e.rs` asserts `send_state == "call-failed"` or `evidence.call_failed == true`, and the router tests added (`tracked.rs`) cover only the probe's mailbox fact.

*Failure case:* A later change in `dispatch.rs` that turns a guest `Err` back into a result is not caught, and the resolved backlog row is open again unseen.

*Fix:* Add one substrate case: wipe the issuer's `obligation` data (`RoymNode::stop(Some(..))`, then resume) so the EEP is unknown, send a demand, and assert the holder's `demand.get` reads `send_state == "call-failed"` and `evidence.call_failed == true`.

*Status:* Fixed (43e04405). Proof: returning a guest refusal as `Ok` from `handle_wire_invoke` makes the test fail at "the holder reads the issuer's refusal as a failed call"; restored.

#### R8 — minor — Inline paths and a dead line in the new code

*Where:* `crates/roym_obligation/src/app/demand.rs:129` (`syneroym_roym_core::deal::LocalText`); `crates/roym_obligation/src/app/records.rs:72`, `:102`, `:128` (`serde_json::Value::as_str`); `crates/roym_obligation/src/app/evidence.rs:104` (`std::slice::from_ref`); tests: `demand/tests/answered.rs:130`, `wire/tests.rs:260`, `drive/tests.rs:732`, `:743`. Dead code: `crates/roym_obligation/src/app/demand/issuer.rs:241` (`let _ = &pure.ver_v;`) and the unused field `ver_v` (`:65`).

*Problem:* AGENTS.md's import rule (types by `use`, no lines with multiple `::`). This is the most common M08E finding, and the plan's section 0 asks for a grep before each commit. The `let _ = &pure.ver_v;` line only hides an unused field.

*Failure case:* None at run time; the rule exists to keep the code readable.

*Fix:* Import `LocalText`, `Value`, `Rejection`, `DemandInput` and `EepDeclinePayload` by `use`; use `slice::from_ref` with `use std::slice;`. Remove `ver_v` from `PureVerified` and the dead line.

*Status:* Fixed (3d4096d4)

#### R9 — minor — Copied helpers and a `too_many_arguments` allow

*Where:* `crates/roym_transaction/src/app/sync/cards/demand.rs:69` to `:75` copies `issuer_given_lines` (`quote_ops/demand.rs:38`); `crates/roym_obligation/src/app/demand/issuer.rs:502` (`version_terms`) and `crates/roym_obligation/src/app/demand.rs:427` (`held_terms`) parse the same EEP terms; `issuer.rs:462` (`offering_title`) and `demand.rs:443` (`offering_title_of`) read the same `title` field; `crates/roym_transaction/src/app/sync/cards.rs:239` has `#[allow(clippy::too_many_arguments)]` on `persist_verified_quote`, while `DemandQuoteCard` already holds the same fields.

*Problem:* AGENTS.md: "Look for an existing helper before writing a new one". Two copies of the issuer-given filter can drift, and then the issuer's and the holder's price checks read different lines.

*Fix:* Call `issuer_given_lines` from the card arm. Keep one EEP-terms parser in `store` or `views` and one title reader. Pass a struct to `persist_verified_quote` (the enquiry arm can build the same one) and drop the allow.

*Status:* Fixed (3d4096d4)

#### R10 — minor — `demand.list` reads every row of `eeps` and of `held`

*Where:* `crates/roym_obligation/src/app/demand/issuer.rs:310` (`paging::filter_map(host, EEPS, None, …)`), `crates/roym_obligation/src/app/demand.rs:234` (the same on `held`); then one `catalog.intent.get` per offering and one `decline:` read per row.

*Problem:* `eeps` holds every version, claim, acknowledgement, demand, decline and outbox row of the issuer (the point of P5), and nothing deletes them until E4c. The wallet calls `demand.list` each time it opens. The plan avoids full scans on the drive; this read is not bounded either.

*Failure case:* An issuer with a few thousand EEP rows waits on a full `eeps` read each time the wallet opens, to list a handful of demands.

*Fix:* Give the demand rows an indexed field that the list can filter on (for example `kind: "demand"` in `IssuerDemandRow` and `HolderDemandRow`, added to the collection's indexes), or keep them in their own collection. Otherwise write the cost in the Deviations and a backlog row for E4c.

*Status:* Fixed (3d4096d4)

#### R11 — minor — status.md test counts do not match the tip

*Where:* `docs/planning/milestones/M08E-eeps/status.md`, E4b row.

*Problem:* The row says `syneroym-roym-obligation` 94 and `syneroym-roym-transaction` 355. `cargo nextest list` at `0a8a6694` gives 95 and 357; `b11e8113` split tests after the counts were taken. The row also names no CI run.

*Fix:* Record the counts from the tip and the green CI run ([49092401499](https://github.com/syneroym/syneroym/actions/runs/49092401499)) when the fixes land.

*Status:* Fixed (3c4f63c8)

## Code review round 2 — Claude Opus 5.5 (Claude Code), 2026-12-13

Code reviewed: the round 1 fixes, `git diff 7e52858c..c9e65b95` on `feat/m08e-e4b-wire-requests` (7 commits, 21 files), [PR #432](https://github.com/syneroym/syneroym/pull/432) (draft). The fixes were written by DeepSeek V4.1 Flash. Main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree; `git pull` said "Already up to date".

**CI.** Run [49113741702](https://github.com/syneroym/syneroym/actions/runs/49113741702) at `c9e65b95` is **red**: Test 6/6 failed. Lints, Test 1/6 to 5/6, Playwright E2E and CLA pass. The one failing test is `roym_browse_e2e::shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit`. It failed on all three tries at `roym_browse_e2e.rs:317`, `elapsed <= 1 s`, with 1.0006 s, 1.013 s and 1.043 s. This PR changes no code on the `shop.browse` path (`roym_catalog`, `roym_directory` and that test are not in the diff), and the same test passed at `0a8a6694`. I read it as a slow runner against a tight time limit, not a fault of this PR. The run must be green before merge, so a re-run is needed. All five demand end-to-end tests passed in that run, the two new ones included.

**Targeted runs.** `cargo nextest run -p syneroym-roym-core -p syneroym-roym-obligation -p syneroym-roym-transaction`: 1,360 run, 1,360 passed (908 + 95 + 357, as status.md says). One mutation check, then I restored the file, and `git status` was clean: without the `if !row.verified` return in `file_demand_quote`, all 357 transaction tests still pass (see R13).

**Summary:** R1 to R11 confirmed fixed. 2 new minor (R12, R13). Both fixed by DeepSeek V4.1 Flash in `386b6823` and `865421c4` on 2026-12-14 (**0 open**).

### Round 1 items, checked

- **R1.** Fixed. `check_demand_evidence` and `check_split_evidence` now require `binding.record_id == payload.eep_record`, and then always check `record.issuer == ver.holder_did`. `check_ack_evidence` requires `ver.version == payload.version` and `ver.holder_did == record.issuer`, and for an acknowledgement of an EEP version also `binding.record_id == payload.acknowledges`. One test per row signs a version 2 whose holder is the non-holder signer and binds the record to it; each answers `BindingMismatch`. Without the new check, the signer check alone would pass these cases, so the tests prove the fix.
- **R2.** Closed by the owner's decision. task.md section 1 records the one exception (1,652,342 bytes, +60%, 2026-12-13), and status.md and the Deviations give the measured cause (dispatch future +36 KB, `drive` +19 KB, about 300 KB of `serde_json` code) and the boxing trial (+1,575 bytes, not kept). The new size, 1,619,659 bytes, is under the ceiling. The ceiling for part 2 is still open, as the Deviation says.
- **R3.** Fixed. The holder's outbox has a budget of 2 attempts. The router's `settle_failed_delivery` extends a call with `retry_until_ms` at the budget instead of giving it up. The test waits past the second attempt, checks that the demand is not `given-up` and still reads `never_through`, then brings the issuer back. `state` is the right field: before `answer_by_secs` and with no answer, `holder_demand_state` passes the send state through. The `attempts == 1` check cannot tell "second attempt not made" from "second attempt deferred", because a deferral does not raise the count. The mutation in the Fixed note still shows the test depends on the extension.
- **R4.** Fixed. A mailbox with a 6-second deposit life holds the demand while the issuer is offline, the issuer's record drops the mailbox, the holder keeps `stored_proof == true` with `direct_delivered == false`, and after the issuer returns the same demand arrives direct with its proof kept.
- **R5.** Fixed in code. `persist_verified_quote` runs first, and `demand.answered` runs only when the stored row is verified. A refusal of `demand.answered` now files the card without a price check, and the Deviation records it. No test covers the new order: see R13.
- **R6.** Fixed. The Deviation now says what `dual_build_parity/demand.rs` covers.
- **R7.** Fixed. `a_refused_demand_ends_call_failed_on_the_holder` wipes the issuer's `obligation` data and checks `send_state == "call-failed"` and `evidence.call_failed == true`. It passed in CI.
- **R8.** Fixed. No inline `a::b::C` paths are left in the four files the finding named, and `ver_v` and the dead line are gone.
- **R9.** Fixed. `issuer_given_lines` is shared, `store::eep_terms` is the one EEP-terms parser, `views::title_of` is the one title reader, and `persist_verified_quote` takes a `VerifiedQuote` struct with no `too_many_arguments` allow.
- **R10.** Fixed. Both demand rows carry `kind: "demand"`, `eeps` and `held` index `kind`, and both lists filter on it. No other row in those collections has a top-level `kind` field (`DemandAnswer.kind` is nested).
- **R11.** Fixed. The counts in status.md match `cargo nextest list` and the run above.

### Findings

#### R12 — minor — A moved doc comment and two small leftovers in the R9 and R10 fixes

*Where:* `crates/roym_obligation/src/app/views.rs:257` to `:266` at `c9e65b95`; `crates/roym_obligation/src/app/store.rs:99` and `:195`; `crates/roym_transaction/src/app/sync/cards/demand.rs:73`.

*Problem:* (a) `title_of` was put between `refusal_reason`'s doc comment and `refusal_reason`. Now `title_of` has two doc lines, the first of them about refusals, and `refusal_reason` has none. (b) `#[serde(default = "demand_kind")]` on both demand rows is a compatibility default for rows written before the field existed. The product is not released, and these rows are new in this same PR. The default also cannot help: a row without `kind` is not in the index, so the filtered list never reads it. (c) `cards/demand.rs` imports `persist_verified_quote` by `use` but names the type `super::VerifiedQuote` inline.

*Failure case:* (a) `cargo doc` and an editor's hover show "The code and detail of a refusal" for `title_of`. (b) and (c) have no effect at run time.

*Fix:* (a) Put `title_of` with its own doc line above the refusal doc comment, so the comment sits on `refusal_reason` again. (b) Remove the `serde(default)` and `demand_kind`. (c) Add `VerifiedQuote` to the `use super::{…}` line.

*Status:* Fixed (386b6823)

#### R13 — minor — No test proves the R5 order, and its Deviation names the wrong thing as stored

*Where:* `crates/roym_transaction/src/app/sync/cards/demand.rs:71` to `:87` at `c9e65b95`; `crates/roym_transaction/src/app/tests/eep/demand.rs`; `docs/planning/changes/roym-obligations/change.md:1591`.

*Problem:* (a) R5 was a major finding, and the fix has no test. Without the `if !row.verified` return, a refused quote calls `demand.answered` again and marks the demand quoted, and all 357 transaction tests still pass. (b) The Deviation says "The card is now stored before `demand.answered` runs". The code stores the quote record first (`persist_verified_quote`: `claim_card_record`, the disclosures and `store_received_quote`). The card row itself is written later, in `finish_quote_filing`.

*Failure case:* (a) A later change moves the `demand.answered` call back above the store, and CI stays green while a dishonest issuer can again hide a missed answer. (b) A reader of the Deviation thinks a transport fault after the store leaves a stored card. It leaves a stored quote with no card, and the deferred card files on the next sync.

*Fix:* (a) In `tests/eep/demand.rs`, file a demand quote card that `store_received_quote` refuses (for example the same `quote_id` with an older `issued_at`, as in R5's failure case), stub `demand.answered` to count its calls, and assert one refusal and zero `demand.answered` calls. (b) Say "The quote is now stored before `demand.answered` runs; the card row follows in `finish_quote_filing`".

*Status:* Fixed (865421c4). Proof: removing the `if !row.verified` return makes `a_refused_demand_quote_card_does_not_answer_the_demand` fail at "a refused card must not answer the demand"; restored.

## Code review round 3 — Claude Opus 5.5 (Claude Code), 2026-12-14

Code reviewed: the R12 and R13 fixes, `git diff bf4a64fb..710b8cfe` on `feat/m08e-e4b-wire-requests` (3 commits, 7 files), [PR #432](https://github.com/syneroym/syneroym/pull/432) (draft). The fixes were written by DeepSeek V4.1 Flash. Main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree; `git pull` said "Already up to date".

**CI.** Run [49118076517](https://github.com/syneroym/syneroym/actions/runs/49118076517) at `bf4a64fb` is green. That commit has the same code as `c9e65b95`, so the round 2 failure of `shop_browse_of_the_read_limit_of_large_offerings_answers_inside_the_call_limit` was a timing flake. Run [49205241766](https://github.com/syneroym/syneroym/actions/runs/49205241766) at `710b8cfe` was still running when I wrote this; CLA passes.

**Targeted runs.** `cargo nextest run -p syneroym-roym-obligation -p syneroym-roym-transaction`: 453 run, 453 passed (95 + 358, as status.md says). `cargo clippy -p syneroym-roym-obligation -p syneroym-roym-transaction --all-targets -- -D warnings` is clean. One mutation check, then I restored the file, and `git status` was clean: without the `if !row.verified` return in `file_demand_quote`, `a_refused_demand_quote_card_does_not_answer_the_demand` fails at `tests/eep/demand.rs:724`.

**Summary:** R12 and R13 confirmed fixed. No new findings. **0 open.**

### R12 and R13, checked

- **R12.** Fixed. The refusal doc comment sits on `refusal_reason` again, and `title_of` has only its own line. The `serde(default)` and `demand_kind` are gone from both demand rows. `VerifiedQuote` is imported by `use`.
- **R13.** Fixed. The new test holds a newer version of the quote, files an older card that `store_received_quote` refuses after the record verifies, and asserts one refusal and no `demand.answered` call. The mutation above shows the test guards the R5 order. The Deviation now says the quote is stored first and the card row follows in `finish_quote_filing`.

### Findings

None.

## Code review round 1 (part E4b2) — Claude Opus 5.5 (Claude Code), 2026-12-14

Reviewed: `git diff origin/main...HEAD` on `feat/m08e-e4b2-wire-requests` at `c48e384a`, part E4b2 only (steps S12 to S17). The prompt named PR #432; that is part 1, already merged as `020d60e1`. This branch is draft [PR #433](https://github.com/syneroym/syneroym/pull/433). The code is by Gemini 3.8 Flash. Main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree; `git pull` said "Already up to date". The last earlier round (round 3 of part 1) has no Fixed or Rejected item that was not already confirmed, so there is nothing to re-check. The `docs/ideas/` commit `7f3147a5` is the owner's own; I did not review it.

**CI.** [Run 49229148129](https://github.com/syneroym/syneroym/actions/runs/49229148129) at `c48e384a`: Lints and CLA pass; Test 1/6 to 6/6 and Playwright E2E were still pending when I wrote this. So CI does not yet prove the full suite.

**Targeted runs.** `cargo nextest list`: `syneroym-roym-obligation` 107, `syneroym-roym-core` 910, as status.md says. One probe test for R14, then I restored the file, and `git status` was clean: a `pendingsplit:` row whose version expired before the drive signs it makes `obligation.drive` answer `-32603` `SigningError::InvalidRecord("expires_at_secs is already past")` on the first run and on the second run. The probe's signer refuses a past expiry, as the production signer does (`crates/core/src/record_signer.rs:224`, `Envelope::unsigned` → `DraftError::ExpiryInPast`).

**Summary:** 1 blocker, 2 major, 5 minor (R14 to R21). **8 open.**

### What was checked and found correct

- **Router retry code (D-E4b-2, P1, P20).** `CALL_RETRY_LATER_RPC_CODE` is `-32089`, a free code. `CallDedupGuard::settle` releases the claim for it, `disposition_of` reads it as `Retry`, `answer_receipt` answers `Handled::NoAck`, `dispatch.rs` reads the guest's inner code through `wasm_guest_error_code` and passes only this one code, and the native shim returns `RpcError::Custom` for it. `handle_wire_invoke` maps only `retry-later` and `rate-limited`, and only for a wire method; a local method keeps `-32602`. The parity test asserts that the `roym_core` copy of the constant equals the `syneroym-rpc` one, so the two cannot drift.
- **Shared admission (D-E4b-13 step 1).** `wire_request::admit_request` keeps part 1's order for both `demand` and `split`: cheap peek, repeat (`dmd:` or `req:`, `decline:`, `pendingdecline:`), pure-crypto verify and signer rule, the `ver:` read, catch-up only when the carried version is newer or the EEP is unknown, then revocations and the byte compare. The demand handler's behaviour is the same as on `main`, apart from the deferred decline signing that the Deviations record.
- **Catch-up rules (D-E4b-14, P5).** `try_catch_up` reads only `restore:latest` in `settings` when there is no restore, verifies pure crypto before any read, checks rules 2 and 3 before the anchor read, reads only this node's own anchor, maps `unknown` to `RetryLater` and stores nothing for it. `record_restore` writes `restore:latest` beside `restore:<n>`, also on a repeated import, and the export leaves it out.
- **Split (D-E4b-13).** Coded checks run in the plan's order, then `check_split_against` (error only), then the limits with the 64-EEP count through the `holder_did` index. The claim round and `req:` are one `create`; a clash with an existing `req:` is a repeat, else a coded `eep-claimed` or `version-superseded`. Part ids use `Origin::SplitPart`, the closing version passes `check_chain_step`, and at most two `deliver` calls of 16 records go out.
- **Holdings (D-E4b-16).** A signer with no live latest version is error only before any anchor read; revocations follow; the hour counter is per holder; only latest live versions are sent, in chunks of 16.
- **Holder delivery.** `accept_delivery` still finds a record's reason before any anchor read: a held prior for a chain step, a `split:` row (with parent, part count and part value checked) for a part, a `holdings:` row for a holdings answer. A different record at a held `(eep_id, version)` becomes a `fork:` row and does not replace the held row. The decline arm also accepts a decline of a split request.
- **Access control.** The wire table keeps its five rows. `split.request`, `holdings.request` and `eep.fork-proof` are local and owner-routed (`eep.fork-proof` through the `eep.` prefix, which the router test asserts).
- **Both builds.** All service code is in shared crates; `dual_build_parity/split.rs` runs a split and a holdings answer in both builds and compares the payloads.
- **Tests and counts.** T44 to T47, T49 to T55, T57 to T61 exist and are wired. status.md's counts match `cargo nextest list`.
- **Sizes and layout.** Every changed Rust file is under 800 lines (largest: `drive/tests.rs` 781, `drive.rs` 701). No `mod.rs`. No planning reference in the new code comments.
- **Backlog.** The three rows of plan section 8 move to "Recently resolved"; "A catch-up with an unreadable anchor is not kept" is in the backlog.

### Findings

#### R14 — blocker — One pending split whose EEP expires before the drive signs it stops `obligation.drive` for ever

*Where:* `crates/roym_obligation/src/app/split.rs:325` to `:369` (`process_pending_split`, `sign_split_records`) and `crates/roym_obligation/src/app/drive/outbox.rs:91` at `c48e384a`; the same `?` pattern at `drive/outbox.rs:78` for pending declines.

*Problem:* `obligation.split` admits a request when `reached_at < expires_at_secs`, and the drive signs the parts and the closing version later. Every one of those versions carries the EEP's `expires_at_secs` as its envelope expiry. When the drive runs at or after that time, the signer refuses the draft (`ExpiryInPast`), `process_pending_split` returns `Err`, and `queue_pending_splits` passes it up with `?`. The drive returns before it sends any `out:` row, polls anything, lapses claims or deletes counters. The `pendingsplit:` row is never deleted, so the next run fails the same way. A split that waited in the issuer's mailbox is admitted by its stored time, so it reaches this state every time it is collected after the expiry. A holder can cause it on purpose by sending a split shortly before the expiry to an issuer that is offline.

*Failure case:* Bob sends a split of an EEP that expires at T to Alice's mailbox at T − 1 hour. Alice's node collects it at T + 1 hour: `reached_at < T`, so the split is admitted. From then on every `obligation.drive` answers `-32603 SigningError::InvalidRecord`. Alice's node sends no decline, acknowledgement, split or holdings answer again, and frees no lapsed claim. Proved with the probe above.

*Fix:* (a) In `process_pending_split`, before signing, when `now >= ver_payload.expires_at_secs`: write the `free:` row for the split's claim round, queue a coded `eep-expired` decline for the request (the decline path, which signs no expiry), and delete the `pendingsplit:` row. (b) In `queue_pending_splits` and `queue_pending_declines`, do not end the drive on one row's error: log it, leave the row, set `again`, and go on with the next row and the rest of the drive. Test: the probe's state (an admitted split whose version is expired at drive time) gives `drive` `Ok`, one `eep-expired` decline queued, the claim round freed, and an unrelated `pending:` row still sent in the same run.

*Status:* Fixed (e7d6aa1b). Proof: making the expiry branch unreachable makes `split_admitted_before_expiry_declines_and_frees_its_claim_at_drive_time` fail with `ExpiryInPast`; restored, it passes.

#### R15 — major — `obligation.acknowledge` reads anchors for any DIDs a caller puts in `versions`, before any cheap check

*Where:* `crates/roym_obligation/src/app/wire.rs:55` and `crates/roym_obligation/src/app/fork.rs:90` at `c48e384a`; `records::verify_with_revocations` loads the anchors first (`records.rs:45`).

*Problem:* For every entry of `versions` (up to 16), `acknowledge` calls `fork::check_issuer_version_envelope`, which calls `records::verify_eep` first. `verify_eep` peeks the issuer and holder DIDs from the unverified payload and loads both anchors before it checks the signature. Only afterwards does `check_issuer_fork_verified` check `issuer_did == me` and read the `ver:` row. Without a restore row, `try_catch_up` answers `NotNewer`, so nothing counts as junk. This is the class of problem that D-E4b-4 and P19 fixed for the demand: expensive reads for a stranger before the cheap checks, outside the junk limit.

*Failure case:* A verified stranger sends `obligation.acknowledge { acknowledgements: [], versions: [16 records naming 32 made-up DIDs] }`. Each call costs 32 anchor lookups (registry or DHT), answers `{}`, and takes no junk count. Within the per-caller slot limit this repeats every call.

*Fix:* In `check_issuer_version_envelope`, do the cheap checks first: parse the envelope, read `issuer_did`, `eep_id` and `version` from the payload, return when `issuer_did != me`, read `ver:<eep_id>:<version>`, and return when it is absent or has the same record id. Only then verify (pure crypto first, then `verify_eep`). Test: an `acknowledge` with 16 versions by unknown issuers reads zero anchors on `TestHost` (as T20 counts them), and a real fork still records a `fork:` row.

*Status:* Fixed (7f15f571). Proof: verifying before the cheap checks makes `versions_by_unknown_issuers_are_checked_without_anchor_reads` read 32 anchors; with the fix it reads 0, and the existing fork test still records its `fork:` row.

#### R16 — major — `obligation` is 204,684 bytes over the ceiling the owner accepted, and no owner decision for part 2 is recorded

*Where:* `docs/planning/milestones/M08E-eeps/status.md:58` to `:66`; `task.md:45`; `docs/planning/changes/roym-obligations/change.md:1605`; `docs/planning/deferred-backlog.md:806` at `c48e384a`.

*Problem:* task.md records one exception: "`obligation` after E4b part 1 may reach 1,652,342 bytes", and "The ceiling for E4b part 2 is set when that part starts". No ceiling for part 2 was set. The implementer applied a new +15% to the part 1 result, and the component is now 1,857,026 bytes. The plan's Q4 (a) is +15% per slice, and E4b is one slice in two PRs, whose limit the owner already raised once. The size rule says "Over a limit, stop and tell the owner". Also, the backlog row says part 2 closed at 1,856,934 bytes; status.md and the change doc say 1,857,026.

*Failure case:* The PR merges with `obligation` +80% over E4a and +12% over the owner's own ceiling, on the implementer's reading of the rule. The next slices (E4c, E5) take 1,857,026 as their base without anyone having agreed to it.

*Fix:* Ask the owner for the part 2 ceiling, and record the answer and its date in task.md section 1 (as for part 1), with the measured cause of the +237 KB. If the owner refuses, shrink the code first. Correct the backlog number to 1,857,026.

*Status:* Fixed (a39d885f). The owner accepted 1,816,883 bytes on 2026-12-14 after the review fixes. task.md section 1 records the ceiling and the measured cause; the backlog row and the change doc show the same number. After the R22 fix the owner raised the ceiling to the newly measured 1,817,034 bytes; task.md, status.md and the change doc now show that number.

#### R17 — minor — A queued coded decline or admitted split is lost across export and import

*Where:* `crates/roym_obligation/src/app/backup.rs:162` (`rebuild_outbox`) and `crates/roym_obligation/src/app/wire_request.rs` (`send_coded_decline`), `crates/roym_obligation/src/app/split.rs:276` (`queue_pending_split`) at `c48e384a`.

*Problem:* The Deviations move the signing of coded declines and splits into the drive through `pendingdecline:` and `pendingsplit:` rows in `outbox`. `outbox` is not in the bundle, and `rebuild_outbox` rebuilds only `pending:` and `poll:`. For a split, the `claim:` and `req:` rows are in `eeps`, so they are exported; on import `rebuild_open_claims` treats the split's claim as an open claim with `quote_expires_at_secs` = the admission time.

*Failure case:* An export runs in the minute between `obligation.split` and the next drive, and the node is restored from it. The split is never signed; the holder's retry is a repeat (`req:` exists) and gets `{}`; the version stays claimed for `CLAIM_HOLD_AFTER_QUOTE_EXPIRY_SECS` and is then lapsed. For a coded decline, the demand gets no answer, and the holder's wallet shows "no answer" for an issuer that did decline.

*Fix:* Keep the pending decline and the pending split (with their envelopes) as rows in `eeps`, written in the same `create` as their fences, and keep only an index in `outbox`, as the `pending:` rows do; `rebuild_outbox` rebuilds the index. Extend the D-E4b-17 round-trip test: export with one pending split and one pending decline, import into a fresh host, run the drive, and find one signed split and one signed decline.

*Status:* Fixed (e850c372). Proof: removing the `eeps`-to-`outbox` rebuild makes `import_restores_a_pending_split_and_a_pending_decline` fail when it looks for the split index; restored, it finds the signed split and the signed decline.

#### R18 — minor — Two planned Deviations are missing from the obligations doc

*Where:* `docs/planning/changes/roym-obligations/change.md:1596` to `:1605` (the part 2 block) and `:824` at `c48e384a`.

*Problem:* Plan section 2.3 asks for a Deviation for the reserved RPC code, and D-E4b-14 marks its rule 4 as a Deviation. Neither is in the part 2 block, and the doc's own text still says the opposite. (a) The wire change: `retry-later` and `rate-limited` answer `-32089` (`CALL_RETRY_LATER_RPC_CODE`), the router's call fence releases the key, the outbox retries, the mailbox pull leaves the message unacknowledged, and `roym_core` keeps a copy of the constant. (b) Catch-up rule 4 (doc line 824) says that with an unreadable anchor the node "keeps the request, and runs the check again on the next `obligation.drive`"; the code answers `retry-later` and keeps nothing.

*Failure case:* A reader of the obligations doc believes the issuer stores a stranger's request while its anchor is unknown, and does not learn that a wire method has a second error code that the sender retries.

*Fix:* Add both bullets to "Different from the plan (E4b), part 2", in the doc's words, with the reason for (b) (a stored request would be a row a stranger can make).

*Status:* Fixed (a39d885f). Both bullets are in "Different from the plan (E4b), part 2": the reserved retry code with its fence, outbox and mailbox effects, and catch-up rule 4 answering `retry-later` and storing nothing.

#### R19 — minor — Catch-up rule 5 records a "fork" row that pairs two different versions

*Where:* `crates/roym_obligation/src/app/catch_up.rs:107` to `:122` and the test at `crates/roym_obligation/src/app/catch_up/tests.rs:281` at `c48e384a`.

*Problem:* When the issuer has signed a version after the restore (rule 5), the code records `fork:<eep_id>:<w.version>:<w record id>` with `existing_record_id` set to the post-restore row's record. That row is usually another version: the test signs the post-restore row as version 2 and `w` as version 3, and asserts the key `fork:…:3:…`. A fork is two versions with the same `(eep_id, version)` (OB-30), and `eep.fork-proof` refuses this pair (`p_a.version != p_b.version`). The stored row says it holds a fork proof, and it does not.

*Failure case:* The wallet shows "two versions of this promise exist" for version 3. A person who takes the two record ids from the row to `eep.fork-proof` gets `eep-invalid`.

*Fix:* Store the post-restore row's version beside its record id (for example an `existing_version` field on `ForkRow`), and say in its doc comment that a rule 5 row pairs a stale holder version with the issuer's newer chain, not two records of one version. Make the test assert both versions.

*Status:* Fixed (3a7df17f). Proof: storing `w_payload.version` on the row instead of `post.version` makes the catch-up test read 3 where it expects 2.

#### R20 — minor — `eep.list` reads every row of `eeps` and of `held` to find fork rows

*Where:* `crates/roym_obligation/src/app/views.rs:94` and `forked_eeps` at `c48e384a`.

*Problem:* `forked_eeps(host, EEPS, None)` and `forked_eeps(host, HELD, None)` call `paging::filter_map` with no filter and keep only `fork:` rows. `eeps` holds every version, claim, demand, decline, `out:` and `sent:` row, so each wallet open reads all of them twice. Part 1's R10 fixed the same pattern for `demand.list`.

*Failure case:* An issuer with many EEPs and deals opens the wallet; the read grows with every row the node ever wrote, though forks are rare.

*Fix:* Give `ForkRow` a top-level `kind: "fork"` and filter `{"kind":"fork"}`; both collections already index `kind` (R10).

*Status:* Fixed (3a7df17f). `ForkRow` now has the indexed `kind: "fork"` field, and `forked_eeps` filters on it. The existing fork test still shows the fork on `eep.list` and `eep.get`.

#### R21 — minor — A dead helper, a new `too_many_arguments` allow, inline paths and copied helpers

*Where:* `crates/roym_obligation/src/app/fork.rs:149` to `:152`; `crates/roym_obligation/src/app/drive.rs:432`; `crates/roym_obligation/src/app/wire.rs:168` and `:173`; the test files `split/tests.rs`, `holdings/tests.rs`, `fork/tests.rs`, `catch_up/tests.rs`; `split.rs` `build_split_rows` and `holdings.rs` `queue_holdings_batches` at `c48e384a`.

*Problem:* (a) `_is_eep_record` is never called; its doc ("Ensures `eep` module import stays aligned") says it exists only to keep an import used. (b) `poll_holder_send` adds `#[expect(clippy::too_many_arguments)]`; part 1's R9 removed the same kind of allow by passing a struct. (c) `super::split::receive_split` and `super::holdings::receive_holdings` are inline paths; `wire.rs` already imports sibling modules by `use super::{…}`. (d) `set_good_anchor`, `setup_pair`, `row_json` and `queued_delivers` are copied into up to four test files, and `catch_up.rs` repeats `wire_request::load_versions` inline. (e) `build_split_rows` and `queue_holdings_batches` build the same chunked `SendState` plus `deliver` `OutRow` pairs, and `SendState { state: "sent", … }` is written out four times; plan section 7.2 asked for one helper.

*Failure case:* No effect at run time. The copies drift apart the next time one of them changes.

*Fix:* (a) Delete `_is_eep_record` and the import it keeps. (b) Pass the poll budget (`polled`, `max_polled`) and `sent_ids` as one struct. (c) Add `holdings` and `split` to the `use super::{…}` list and call `split::receive_split`. (d) Move the four test helpers to `app/tests.rs` and call `wire_request::load_versions` from `catch_up.rs`. (e) One helper that turns `(request id, envelopes, reply_to)` into the send and `out:` rows, used by both, and a `SendState::new(key)`.

*Status:* Fixed (b701f894). `_is_eep_record` is gone, `PollBudget` replaces the argument allow, `wire.rs` imports `holdings` and `split`, the four fixtures live in `app/tests.rs`, `catch_up.rs` calls `wire_request::load_versions`, and `wire::deliver_chunks` plus `SendState::new` build the send and `out:` rows in one place.

## Code review round 2 (part E4b2) — Claude Opus 5.5 (Claude Code), 2026-12-14

Code reviewed: the R14 to R21 fixes, `git diff d98dca54..3afb6f90` on `feat/m08e-e4b2-wire-requests` (7 commits: `e7d6aa1b`, `7f15f571`, `e850c372`, `3a7df17f`, `b701f894`, `a39d885f`, `3afb6f90`), draft [PR #433](https://github.com/syneroym/syneroym/pull/433). The fixes are by DeepSeek V4.1 Flash. Main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree; `git pull` said "Already up to date".

**CI.** [Run 49229148129](https://github.com/syneroym/syneroym/actions/runs/49229148129) at `c48e384a` was cancelled when the fixes were pushed, so it proves nothing. [Run 49242152367](https://github.com/syneroym/syneroym/actions/runs/49242152367) at `3afb6f90`: CLA passes; Lints, Test 1/6 to 6/6 and Playwright E2E were still pending when I wrote this. CI does not yet prove the full suite.

**Targeted runs.** `cargo nextest run -p syneroym-roym-obligation`: 110 run, 110 passed (107 plus the three new tests). `cargo nextest list -p syneroym-roym-core`: 910. `mise run build:roym` built every component; the `obligation` component (`target/wasm32-wasip1/release/syneroym_roym_obligation.wasm`, the file `cargo component build` writes) is 1,816,883 bytes, the same as the recorded ceiling. One probe test for R22, then I restored the file, and `git status` was clean: with the version's five coded declines for the day already taken, an expired `pendingsplit:` row makes `obligation.drive` answer `again: true` on three runs in a row, and the row stays.

**Summary:** R14 to R21 confirmed fixed. 2 new: 1 minor (R22), 1 nit (R23). Both fixed by DeepSeek V4.1 Flash in `698f984b` and `8015bc3b` on 2026-12-14 (**0 open**).

### R14 to R21, checked

- **R14.** Fixed. `process_pending_split` checks `now >= expires_at_secs` before it signs, queues a coded `eep-expired` decline, writes the `free:` row (`FreeWhy::Lapsed`) and drops the pending row. `queue_pending_splits` and `queue_pending_declines` no longer end the drive on one row's error. The new test runs the round 1 probe's state: the drive answers `Ok`, frees the round, still sends an unrelated row in the same pass, and the next pass queues the decline. The way a failing row is retried is not right yet; see R22.
- **R15.** Fixed. `check_issuer_version_envelope` now parses the payload, compares `issuer_did` with this node's DID, and loads the stored `ver:` row before `records::verify_eep`. Only a version of this node's own, at an `(eep_id, version)` it holds with another record id, reads anchors, and those are this node's own anchors. The new test sends 16 versions by unknown issuers and asserts no anchor read.
- **R16.** Fixed. task.md section 1, the change doc, the backlog row and the status.md size table all give 1,816,883 bytes, the owner's part 2 ceiling of 2026-12-14. My build of `3afb6f90` gives the same number. The stale 1,856,934 is gone.
- **R17.** Fixed. A pending decline and a pending split now live in `eeps` (`penddecl:`, `pendsplit:`), so a bundle carries them. `outbox` keeps a `PendingRowIndex`, `rebuild_outbox` rebuilds it on import, and `read_outbox` drops an index whose row is gone. The new round-trip test signs both after an import.
- **R18.** Fixed. "Different from the plan (E4b), part 2" in the obligations change doc has both bullets: the `-32089` retry-later code with its fence, outbox and mailbox effects, and catch-up rule 4 answering `retry-later` with no stored row.
- **R19.** Fixed. `ForkRow` has `existing_version`, and its doc comment says a rule 5 row pairs a stale holder version with the issuer's newer chain. The catch-up test asserts `version` 3 and `existing_version` 2.
- **R20.** Fixed. `ForkRow` has `kind: "fork"`, `kind` is indexed in both `eeps` and `held`, and `forked_eeps` filters on it, then on `eep_id` in memory.
- **R21.** Fixed. `_is_eep_record` and the `too_many_arguments` expect are gone (`PollBudget`), `wire.rs` imports `holdings` and `split`, the four test fixtures are in `app/tests.rs`, `catch_up.rs` calls `wire_request::load_versions`, and `wire::deliver_chunks` with `SendState::new` builds the send rows in one place. Two new inline paths came with R15's test; see R23.

### Findings

#### R22 — minor — A pending row that keeps failing makes the drive run again every second, and the decline cap can keep an expired split for a day

*Where:* `queue_pending_splits` and `queue_pending_declines` in `crates/roym_obligation/src/app/drive/outbox.rs`, and the expiry branch of `process_pending_split` in `crates/roym_obligation/src/app/split.rs:364`, at `3afb6f90`.

*Problem:* Two parts.
(a) When a pending row's work fails, both functions set `more = true`, so `obligation.drive` answers `again: true`. The wake worker (`crates/substrate/src/runtime/wake.rs:268`) treats `again` as "work is waiting" and calls the drive again on its next 1-second tick. A row that fails on every pass therefore makes the drive run about once a second instead of once a minute, with no log, for as long as the failure lasts. `DriveOutput::again` is documented as "a per-run bound stopped the pass early", which is no longer true. My round 1 fix text for R14 asked for "set `again`"; that was wrong.
(b) The expiry branch calls `send_coded_decline`, which takes the version's daily decline count (`DECLINE_DAY_LIMIT` = 5) and fails with `decline-cap` when it is full. The row then fails on every pass until the day window ends, and its claim round stays held.

*Failure case:* The holder has had five coded declines on one version today (for example five split requests over the limits). A sixth, valid split request waits in the issuer's mailbox and is collected after the version expired. Every drive pass now fails that row and answers `again: true`. The probe shows `DriveOutput { again: true }` on three runs in a row with the `pendingsplit:` index still there. On a node, the drive runs every second for the rest of the day. A failure that does not end (for example a signing error) makes it run every second with no end.

*Fix:* (a) Do not set `more` for a row that failed. Leave the row; the normal 60-second pass tries it again. Keep `again` only for the per-run bound, as its doc says. (b) In the expiry branch, when `send_coded_decline` answers `decline-cap`, still write the `free:` row and drop the pending row: the version is expired, and the holder has had its declines for the day. Test: the probe's state (cap full, expired pending split) gives `again: false`, a `free:` row and no `pendingsplit:` index after one pass.

*Status:* Fixed (698f984b). Proof: restoring `more = true` on a failed split makes `a_failing_pending_split_waits_for_the_next_normal_pass` fail at "a row that failed is not a reason to run again"; restoring the strict `?` decline path makes `an_expired_split_with_a_full_decline_cap_still_frees_its_claim` fail without the `free:` row. Both restored, the tests pass.

#### R23 — nit — Two inline paths in the new acknowledge test

*Where:* `crates/roym_obligation/src/app/wire/tests.rs:159` and `:174` at `3afb6f90`.

*Problem:* `versions_by_unknown_issuers_are_checked_without_anchor_reads` writes `crate::app::tests::clock_now()` and `crate::app::tests::holder_did()`, while the file already imports from `tests::{…}` at line 19. AGENTS.md asks for `use` imports instead of inline paths.

*Failure case:* None at run time; it breaks the import rule that R21 fixed elsewhere.

*Fix:* Add `clock_now` and `holder_did` to the existing `tests::{…}` import and call them by name.

*Status:* Fixed (8015bc3b). `clock_now` and `holder_did` are in the existing `tests::{…}` import, and the test calls them by name.

## Code review round 3 (part E4b2) — Claude Opus 5.5 (Claude Code), 2026-12-14

Code reviewed: the R22 and R23 fixes, `git diff 1d1a98e7..1c021289` on `feat/m08e-e4b2-wire-requests` (3 commits: `698f984b`, `8015bc3b`, `1c021289`), draft [PR #433](https://github.com/syneroym/syneroym/pull/433). The fixes are by DeepSeek V4.1 Flash. Main checkout `/Users/pari/gitSyneroym/syneroym`, not a git worktree; `git pull` said "Already up to date".

**CI.** [Run 49242152367](https://github.com/syneroym/syneroym/actions/runs/49242152367) at `3afb6f90` was cancelled by the next push. [Run 49244988155](https://github.com/syneroym/syneroym/actions/runs/49244988155) at `1c021289`: CLA passes; Lints, Test 1/6 to 6/6 and Playwright E2E were still pending when I wrote this. No full CI run of part 2 has finished yet, so CI does not yet prove the full suite.

**Targeted runs.** `cargo nextest run -p syneroym-roym-obligation`: 112 run, 112 passed (110 plus the two new R22 tests). `mise run build:roym` rebuilt every component; the `obligation` component is 1,817,034 bytes, the number task.md, status.md, the change doc and the backlog now give. No doc outside this review still says 1,816,883.

**Summary:** R22 and R23 confirmed fixed. No new findings. **0 open.**

### R22 and R23, checked

- **R22.** Fixed. `queue_pending_declines` and `queue_pending_splits` answer `rows.len() > max` only, so `again` again means only "a per-run bound stopped the pass early", as `DriveOutput` says. A failed row stays and the 60-second pass tries it again. In the expiry branch of `process_pending_split`, a `decline-cap` refusal from `send_coded_decline` no longer returns: the `free:` row is written and the pending row is dropped; any other error still returns. `an_expired_split_with_a_full_decline_cap_still_frees_its_claim` is the round 2 probe's state and asserts `again: false`, the `free:` row, no `pendingsplit:` index and the unrelated row sent. `a_failing_pending_split_waits_for_the_next_normal_pass` asserts `again: false` with the row kept. A row that fails for ever is now tried once a minute with no log; the guest services have no log channel, so that is accepted.
- **R23.** Fixed. `clock_now` and `holder_did` are in the existing `tests::{…}` import of `wire/tests.rs`, and the third inline use of `clock_now` in that file is gone too.
- **R16 ceiling.** The R22 fix grew `obligation` by 151 bytes. The owner's part 2 ceiling is now recorded as 1,817,034 bytes, the measured size, in all four docs.

### Findings

None.
