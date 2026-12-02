# M08D slice D2 — Images: implementation plan

*Reader: the developer (or AI) who builds slice D2, and the project owner,
who answers the questions in section 2.1. You do not have the planning
conversation. This plan is meant to stand alone.*

**Status: plan written, 2026-12-01, by Claude Opus 5.5 (Claude Code).
Plan review round 1 (Claude Sonnet 5.5, [slice-d2-review.md](slice-d2-review.md))
found 15 items, and fix round 1 changed this plan for all of them. Confirm
round 1 found 6 more (P16 to P21), and fix round 2 (Claude Opus 5.5,
2026-12-01) changed this plan for all of them. The owner answered
section 2.1 on 2026-12-01: Q1 (a), Q2 (c), Q3 (a), Q4 (a), Q5 (a),
Q6 (a), each the plan's recommendation. Every step below follows these
answers.**

**Base.** `main` at `2e12d787` (D1b merged as PR #408). The plan was
first written on the D1b branch at `41f89d85`; the plan review checked
every link again on `feat/m08d-d2-images` (`main` plus this plan's doc
commits), and fix round 2 checked the links it added on the same tree.
All hold. Links are relative to this folder.

**Dependencies.** [task.md](task.md), section 4: D2 comes after D1, and
nothing runs beside it. D1a and D1b are merged on `main`, and the
[slice D1 review](slice-d1-review.md) has 0 open items. The D2 code work
can start when the owner has answered section 2.1.

**Size and PRs.** task.md sizes D2 as M. Checked against the code, it is
about 1,400 lines of production code (core 420, `catalog` 430,
`directory` 110, `profile` 30, the query library 15, `roymctl` 10, Hub 400),
and about the same again in tests. That is between M and L. This plan keeps
**one PR**: no clean cut exists. The upload, the record field, the
`owners` list and `shop.image` share one storage design, and a reviewer
needs all of them to check it. Branch: `feat/m08d-d2-images`. It exists
already (cut from `main` and pushed), and holds this plan's doc commits.

## 0. Read first, and the rules

- `AGENTS.md`. The rules this slice touches most:
  - `mise run verify` before you finish (background job, about 20 minutes,
    no `--skip` in the final run).
  - No planning ids in code, comments, test names or `.wit`, `.toml`,
    `.json`, `.ftl` files: no "M08D", "D2", "SH-3", "IN-15", "Q2",
    "D-D2-4" or review ids. ADR numbers are allowed.
  - Comments never cite size rules.
  - **File size.** Production `.rs` files at most 800 lines. New test `.rs`
    files at most 800 lines. Files on `xtask/oversized-test-files.txt` may
    not grow (section 7.3). Put new code in new files.
  - **Function size.** `clippy::too_many_lines` at 100. Add no suppression.
  - **Module layout.** `foo.rs` beside `foo/`, never `mod.rs` in `src/`.
  - **Ports.** Two-node tests use `common::alloc_ports` and the shared
    harness (`crates/substrate/tests/common`), never a literal.
  - The import clean-up pass, the deferred backlog, the living-docs
    close-out, the demo close-out and the ratchet updates.
  - Every `roym_*` crate change needs `mise run build:roym` before you
    trust a parity run ([task.md](task.md), section 1).
  - Do not commit on `main`.
- [task.md](task.md): section 3 (D2), section 1 (shared parts W2 and W3,
  and the component size limit), section 2 (facts), section 4 (order),
  section 7 (backlog rows).
- The shop change, all of it:
  [roym-shop](../../changes/roym-shop/change.md). It owns every `SH-*`
  row, the image design ("Images") and the outbound call ("How a client
  reaches another person's shop"). Its `## Deviations` section wins over
  its main text; this plan adds rows there (section 2.3).
- The intents change: [roym-intents](../../changes/roym-intents/change.md).
  It owns IN-14 to IN-16, the admit table of `catalog` and its bounds
  ("The admit table of `catalog`"), `shop_address` ("How another node
  finds the shop") and the image limits ("Image limits").
- The D1 plan ([slice-d1-implementation-plan.md](slice-d1-implementation-plan.md)),
  for the record's layout after D1b, and its review file
  ([slice-d1-review.md](slice-d1-review.md)). Section 7.6 says how this plan
  avoids the kinds of findings it holds.

### Terms used in this plan

- **Image:** one picture of an offering, stored in the owner's blob store.
  **Thumbnail:** a small copy of it, at most 32,768 bytes.
- **Image reference** (`ImageRef`): the signed description of one image in
  an offering: its hash, type, size, width, height, the thumbnail's hash,
  and alt text with a language tag (W2).
- **Blob store:** the substrate's content-addressed, encrypted file store
  for a service (`syneroym:blob-store`). A blob's id is the SHA-256 of its
  plaintext, as 64 lowercase hex characters. Each service sees only its
  own blobs.
- **Part:** a piece of an image. An image travels in parts, because the
  Hub's route to its own node caps a request and an answer at 1 MiB. An
  **upload part** (Hub to its own node) is at most 524,288 bytes (512 KiB).
  A **read part** (an answer of `shop.image` or `intent.image-get`) is at
  most 262,144 bytes (256 KiB), because it may cross a slow link inside a
  2-second limit (Q6).
- **Admit table:** a service's list of methods that another node may call
  (`WIRE_REACHABLE`), each with a rule (`Open` or `VerifiedOnly`). Every
  other method answers `-32013` off the node.
- **`shop_address`:** the routing id of the owner's `catalog` service. A
  node uses it to call that `catalog` from another node.
- **Served:** `shop.image` answers for a hash only when the `intents` row
  of one of the hash's owners says, at the time of the call, that the
  offering is an active offering whose current version names the hash.
  The `shown` flag on an owner entry is only a hint that says which owner
  rows to read first. It is never trusted alone (D-D2-5).
- **Re-encode:** decode an image and write it again. This drops every
  piece of metadata, such as a phone's GPS position.

## 1. What D2 does, in one paragraph

After D2, a person can add up to 8 images to an offering in the Hub. The
browser makes each image smaller, removes its metadata by drawing it
again, makes a thumbnail, and uploads both to the person's own node in
parts. The node checks the type, the size, the width and height, and that
no metadata is left, and stores both in the `catalog` service's blob
store. The offering's signed record names each image by its hash. Another
node can now read the full image or the thumbnail by hash from the owner's
`catalog`, with `shop.image`, the first method in `catalog`'s new admit
table. Only images of current, active offerings are served. A person's
Hub reads another person's image through its own node, with
`directory.shop-call`, and shows it only when the bytes match the signed
hash. Each offering also carries the owner's `shop_address`, which the
person saves once in their profile.

## How this is shown to an end user

D2, the person who offers something (Bob):

- Bob opens his profile in the Hub. A new field holds his shop address.
  He pastes it once, as he did for his conversation address.
- Bob opens "Listings" and writes an offering, for example "Cotton kurta".
- He taps "Add image" and picks a photo. The photo appears in the form, with
  a field for a short description of the picture. He saves.
- Next to "Active", the form says that anyone who has his shop address can
  see this listing and its images.
- His list of listings shows the photo next to "Cotton kurta".

D2, the person who looks (Alice):

- Alice searches Bob's directory. The result for "Cotton kurta" has a
  "Show photo" button.
- She taps it. Her node asks Bob's node for the photo, and the photo
  appears. If the photo was changed on the way, she sees "Photo not
  available" instead.

How a developer can see it work:

- `cargo nextest run -p syneroym-roym-core image::`: each format's header
  check, the size and side limits, and each kind of metadata refused.
- `cargo nextest run -p syneroym-substrate --test roym_shop_e2e`: node A
  stores an image on an active offering; node B reads it in parts through
  `directory.shop-call`, and the joined bytes hash to the signed hash. A
  stranger's wire call to any other `catalog` method answers `-32013`.
- `mise run demo`: story 70 shows Bob adding the image and the photo on
  his list, and Alice tapping "Show photo" on her search
  result).

## 2. Points for the owner

### 2.1 Questions

Each question has options and a recommendation. A decision that a change
doc or task.md already records is not asked again (section 5 lists the ones
this plan follows).

**The owner answered all six on 2026-12-01, each with the recommended
option:** Q1 (a) the browser re-encodes, Q2 (c) the photo on a search
result loads on a tap, Q3 (a) the shop address in the profile and the
listing editor, Q4 (a) every image JPEG, Q5 (a) no images in the backup
bundle, Q6 (a) a read part of 256 KiB. The options that were not chosen
stay below as the record of the choice. The rest of the plan describes
only the chosen ones.

#### Q1. Where are images re-encoded? (the size probe)

**Owner answer (2026-12-01): (a).**

task.md asks for a size probe first. I built it on 2026-12-01: a small
`wasm32-wasip2` program with the workspace's release profile
(`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`,
`strip = true`), once with no image code and once with `image` 0.25.10
(`default-features = false`). It decodes with a 4,096-pixel limit,
re-encodes, makes a 320-pixel JPEG thumbnail and hashes with `sha2`.

| Variant | Size (bytes) | Added (bytes) |
| --- | --- | --- |
| Base (reads input, hashes it) | 75,429 | — |
| `image` with JPEG, PNG and WebP | 632,224 | +556,795 |
| `image` with JPEG and PNG | 455,376 | +379,947 |
| `image` with JPEG only | 338,720 | +263,291 |

`catalog` is 1,084,691 bytes after D1b (task.md section 1). Its limit for
new record code is 15%, about +162,700 bytes. Every variant is over it,
even JPEG alone. Two more facts point the same way:

- A guest call is stopped after 5 seconds of wall clock
  ([sandbox.rs:68](../../../../crates/core/src/config/sandbox.rs#L68)), and
  a component has 256 MiB of memory
  ([sandbox.rs:452](../../../../crates/core/src/config/sandbox.rs#L452)).
  Decoding and re-encoding a 16-megapixel photo in WASM in one call is
  slow and uses about 64 MB per decoded copy.
- `image-webp` encodes WebP only losslessly, so a lossy WebP photo would
  grow when the node re-encodes it.

Options:

- **(a) The shop change's fallback.** The Hub draws the image to a canvas,
  scales it, encodes it as JPEG and makes the thumbnail. Drawing removes
  metadata. The node never decodes. It reads the type from the first bytes,
  reads the width and the height from the header, walks every segment or
  chunk, and refuses any that is not on a short list of allowed ones
  (D-D2-2). About 300 lines of hand-written Rust in `roym_core`, no new
  dependency. **Recommended.** With this option, the node's walk and the
  browser's output carry the whole "no metadata" promise. So the walk
  refuses bytes after the end marker and the JPEG segments that can hold a
  second picture (D-D2-2), and step S8 checks the output of each browser
  engine (D-D2-9, `prepare.ts`).
- (b) Decode on the node with `image` (JPEG only), and raise `catalog`'s
  limit for this slice. +263 KB, slower calls near the 5-second limit, and
  PNG and WebP uploads refused.
- (c) A new service only for images. A new component, a new manifest entry
  and a new sibling edge, for one job the browser already does.

#### Q2. Does Alice's search result show Bob's image in D2?

**Owner answer (2026-12-01): (c), on a tap.**

task.md lists for the Hub only "image upload in the listing editor, and the
image on the owner's own listing". But SH-3 says "the Hub does not show the
image" when a byte changed, and SH-17 is the buyer's call. With nothing on
the buyer's side, both are proven only by Rust and unit tests until D5.

Options (a) and (c) share the same base. The federated query library adds
two fields to each merged hit: `shop_address` and the first image's
`thumb_hash`, both read from the verified offering
([merge.rs:22](../../../../crates/roym_federated_query/src/merge.rs#L22)).
The Hub reads the thumbnail through `directory.shop-call`, checks its hash,
and shows it, or shows "Photo not available". About 15 lines in the
library and 40 to 60 in the Hub. D4 later adds the directory's stored copy
as a second source (SH-4).

The cost to think about: `shop_address` is chosen by whoever signed the
offering, and that can be a stranger. To read the photo, Alice's node
opens a connection to the node that the stranger named. That node learns
that Alice's node looked, when, and from which network address (like a
tracking image in an email). It can also answer slowly, up to the
2-second limit for each call.

- (a) Yes, and the Hub loads each hit's photo by itself when the hit is
  shown. Then the Hub must limit it: one call per distinct `shop_address`
  per result page, at most 4 calls at once, at most 10 per result page, no
  retry, a cache by hash for the session, and a Hub setting that turns
  automatic photos off. Every search view contacts the nodes that the
  hits name, with no click.
- (b) No. The Hub's read-and-check helper is built and unit-tested, but
  nothing calls it on a hit until D5. A deviation on SH-3 says so.
  Cheapest, and the buyer's side of SH-3 and SH-17 is proven only by Rust
  and unit tests in D2.
- **(c) Yes, on a tap.** Each hit with a `thumb_hash` shows a "Show photo"
  button. A tap reads that one thumbnail, then shows it or "Photo not
  available". No node is contacted until the person asks. Story 70 shows
  the full path between two nodes, and the privacy rule is simple to
  write in the user doc. **Recommended.** D5's offering page can decide
  again for its own screen, with D4's stored copy as a source that needs
  no call to the owner's node.

#### Q3. Where does a person type the shop address?

**Owner answer (2026-12-01): (a).**

From D2, `intent.set` refuses an offering with no `shop_address`
(`shop-address-required`, IN-16). It copies the value from its input or
from the profile, as it does the conversation address. No service can
learn its own routing id (checked: `invocation` answers only the caller,
`app-config` has only `get` and `get-section`; backlog row "No host
surface reports a service its own routing address"). So the person
must paste it, as they paste the conversation address today.

- **(a) In the profile screen, and as an optional field in the listing
  editor, next to the conversation address field.** `roymctl roym address`
  prints the value. The editor field mirrors today's
  `.listing-address-input`, so the e2e helper that fills one fills the
  other, and no Playwright test needs a profile saved by an earlier test
  (step S9). **Recommended.**
- (b) In the profile screen only. Every Playwright test that saves a
  listing then needs a profile with a shop address first.

#### Q4. Does the Hub keep PNG images as PNG?

**Owner answer (2026-12-01): (a).**

The browser can encode JPEG on every engine. Some browsers cannot encode
WebP from a canvas.

- **(a) Every uploaded image becomes a JPEG** (quality 0.85, then 0.7, then
  0.5, until it is at most 2,000,000 bytes), and every thumbnail too. A
  transparent PNG gets a white background. **Recommended:** one path,
  smallest files, and the node still accepts PNG and WebP from other
  clients.
- (b) A PNG stays PNG when the result fits. A second path in the Hub and
  in story tests.

With either option, a **thumbnail** is always JPEG: `intent.image-put`
refuses any other thumbnail type (`image-type`, `data.image: "thumb"`).
The record signs only the full image's `media_type`, so a fixed thumbnail
type means a reader never needs a type that nobody signed (D-D2-9,
`read.ts`).

#### Q5. Do images go into the `catalog` backup bundle?

**Owner answer (2026-12-01): (a).**

`catalog.export` writes only the `intents` section
([backup.rs:35](../../../../crates/roym_catalog/src/app/backup.rs#L35)).
After a restore, an offering names images that the new node does not hold.

- **(a) Not in D2.** The Hub shows "image missing" for such an image, and
  the person adds it again. A backlog row records it (target TBD). The
  bundle format has no binary section today, and a bundle of 8 images of
  2 MB each per offering is a design of its own. **Recommended.**
- (b) Add the images to the bundle in D2, as base64 in a new section.

A restore has a second effect, on a node that already has offerings: the
import replaces `intents` rows by id, so an offering can change its
status or its images with no `intent.set`. D-D2-5 makes this safe with
either option: `shop.image` checks the current `intents` row on every
call, and the import updates the image owners after it writes.

#### Q6. How large is a read part?

**Owner answer (2026-12-01): (a), 256 KiB.**

`shop.image` crosses the network inside `directory.shop-call`'s 2-second
limit. A part of 512 KiB is about 700 KB of base64, so the whole call
needs about 2.8 Mbit/s, including the connection setup and the owner's
read. On a weak mobile link every full-image part then answers
`timed-out`. The thumbnail (at most 32,768 bytes) loads, but no full image
does. This matters from D5, which shows full images. Also, the blob store
decrypts an encrypted blob from byte 0 even when a read starts at an
offset
([download_session.rs:12](../../../../crates/data_blob/src/object_store_impl/download_session.rs#L12)),
so a read of the last part of a 2 MB image costs a 2 MB decrypt.

- **(a) A read part is at most 262,144 bytes (256 KiB)**
  (`READ_PART_BYTES`), about 350 KB of base64, so about 1.4 Mbit/s is
  enough. An upload part stays 524,288 bytes, because it goes only from
  the Hub to its own node. A 2 MB image is read in 8 calls, and the whole
  read decrypts about 9 MB in all (0 + 0.25 + … + 1.75 MB of skipped
  bytes, plus 2 MB). The shop doc says "at most 512 KiB", so this is
  inside its rule, and the Hub's loop already uses the length of each
  answer. **Recommended.**
- (b) 512 KiB for both. Half the calls and about half the decrypt work,
  but full images fail on links slower than about 3 Mbit/s.

### 2.2 Points found while reading

1. **The shop doc's 10-second time limit cannot work.** A guest call is
   stopped after 5 seconds of wall clock, and waiting on an outbound call
   counts ([directory.rs:61](../../../../crates/roym_core/src/directory.rs#L61)
   to `:67`; [sandbox.rs:68](../../../../crates/core/src/config/sandbox.rs#L68)).
   The Hub's call also waits inside `web`'s own 5 seconds. So
   `directory.shop-call` uses today's `DEFAULT_SOURCE_TIMEOUT_MS` (2,000 ms,
   [directory.rs:59](../../../../crates/roym_core/src/directory.rs#L59)),
   as `publish_to_source` does. A deviation on the shop doc records it.
2. **A part and an image can have the same hash.** The blob store keys a
   blob by the SHA-256 of its bytes, per service
   ([object_store_impl.rs:45](../../../../crates/data_blob/src/object_store_impl.rs#L45)).
   In the fallback the node stores the bytes it was sent, so an image of
   one part has exactly its part's hash. If `intent.image-put` then
   "deletes the parts", as the shop doc says, it deletes the image. The
   same happens when a person uploads again an image that an offering
   already uses. D-D2-4 sets the rule: a blob is deleted only when no row
   of either collection still names its hash.
3. **The off-node probe test asserts that every `catalog` method refuses.**
   [contract.rs:192](../../../../crates/roym_web/tests/method_contract/contract.rs#L192)
   lists `catalog` in the group that must answer `-32013` for every method
   (`:198`). D2 moves `catalog` to the branch that reads an admit table,
   as `directory` has today (`:218` to `:250`).
4. **The parity proxy routes a foreign wire call to `directory` only.** On
   the native build, `TestNativeServiceProxy` sends every foreign wire
   route to `directory_wire`
   ([test_proxies.rs:114](../../../../crates/roym_web/tests/dual_build_parity/test_proxies.rs#L114),
   `:129` to `:146`). A shop call needs a `catalog_wire` instance and a
   route name for it. `helpers.rs` is on the oversized list at 1,248 lines,
   so the new route goes with a move of code out of it (section 7.3).
5. **The stranger test helper is fixed to `directory`.**
   `stranger_wire_invoke` sends to `DIRECTORY_INTERFACE`
   ([roym_flow.rs:16](../../../../crates/substrate/tests/common/roym_flow.rs#L16),
   `:26`). D2 gives it an interface argument.
6. **The page's security policy allows `data:` images, not `blob:`.**
   [index.html:16](../../../../crates/roym_web/ui/index.html#L16) has
   `img-src 'self' data:`. So the Hub shows an image as a `data:` URL, and
   the policy does not change. The Hub already uses `crypto.subtle`
   ([login.ts:164](../../../../crates/roym_web/ui/src/session/login.ts#L164)),
   so SHA-256 in the browser needs nothing new.
7. **vitest runs in jsdom, which has no canvas.**
   ([vite.config.ts](../../../../crates/roym_web/ui/vite.config.ts),
   `environment: 'jsdom'`). The canvas re-encode is tested only in
   Playwright (story 70). Every other Hub image function is a pure
   function with a unit test.
8. **`catalog` needs no new manifest setting.** A cross-node call to a
   physical service id needs only `visibility = "public"`, which `catalog`
   has ([roym.toml:64](../../../../crates/roym_core/app/roym.toml#L64)).
   `topology_visibility` is for app-scoped host names only
   ([developer-guide.md:500](../../../developer-guide.md#L500)).
9. **The blob store is wired on both builds, and in the parity harness.**
   The substrate passes `max_blob_bytes` (100 MiB by default,
   [base.rs:59](../../../../crates/core/src/config/base.rs#L59)) to the
   provider ([runtime/router.rs:683](../../../../crates/substrate/src/runtime/router.rs#L683));
   the parity harness has an in-memory provider on each build
   ([helpers.rs:916](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L916),
   `:1030`). `roym_core`'s `TestHost` has no blob store (each method is
   `unimplemented!()`, [stubs.rs:45](../../../../crates/roym_core/src/testing/stubs.rs#L45)),
   so `catalog`'s image code is tested through `method_contract` and parity,
   as all `catalog` code is.
10. **The existing base64url helpers fit.** `signed_record` exports
    `encode_base64url` and `decode_base64url`
    ([disclosure.rs:47](../../../../crates/signed_record/src/disclosure.rs#L47)),
    and `roym_core` re-exports them. A part travels as unpadded base64url.
    No new dependency.
11. **The route rows already cover the Hub's new calls.** `intent.` goes to
    `catalog` and `directory.` to `directory`
    ([router.rs:32](../../../../crates/roym_core/src/router.rs#L32),
    `:59`). No `shop.` row is added: the Hub never calls `shop.*` itself.
12. **The new `images` field breaks 16 Rust literals of `IntentPayload` in 9
    files** (the D1 review's P2 lesson): `catalog`'s `build_payload`; in
    `roym_core`, `as_listed/tests.rs` (2), `intent/as_listed/tests.rs`,
    `intent/tests.rs` (2), `record/tests/wire_words.rs`; `directory`'s
    `search_ops/tests.rs`; the query library's `tests/helpers.rs` (5);
    `transaction`'s `tests/as_listed_fixture.rs` (2); parity's
    `as_listed.rs`. The new profile field breaks 5 literals of
    `ProfilePayload` (4 in `person.rs`, 1 in `profile_ops.rs`; the
    platform `conversation` crate has its own type of the same name). Each has an
    owning step (section 6).
13. **About 80 `intent.set` calls in 25 test files save an offering**, and
    each must now carry a `shop_address` (or have a profile that does).
    Most pass `conversation_address` explicitly today, so each gets
    `shop_address` next to it, mostly through shared helpers
    (`full_offering_params` in parity's `fixtures.rs:93`, `offering_params`
    in `roym_directory_e2e.rs:70`). Step S6 lists them.
14. **The backup import is a third writer of `intents`.** It replaces rows
    by id with `batch_mutate`
    ([backup.rs:42](../../../../crates/roym_catalog/src/app/backup.rs#L42)
    to `:106`) and never calls `write_version`. So an image's owner data
    cannot be the only thing that decides whether `shop.image` answers.
    D-D2-5 checks the `intents` row itself on every call, and the import
    updates the owners after it writes.
15. **A read at an offset decrypts from byte 0.** `open_download(hash,
    offset)` decrypts and hashes the plaintext from the start and drops
    the first `offset` bytes
    ([download_session.rs:12](../../../../crates/data_blob/src/object_store_impl/download_session.rs#L12)).
    So the cost of a `shop.image` call grows with its offset (Q6).
16. **A read of a missing collection fails with `collection-not-found`**
    ([data-layer.wit:82](../../../../crates/wit_interfaces/wit/data-layer/data-layer.wit#L82)).
    `shop.image` never creates a collection (D-D2-6), so it maps this
    error to `image-not-found`. The blob store can also answer
    `quota-exceeded`
    ([blob-store.wit:6](../../../../crates/wit_interfaces/wit/blob-store/blob-store.wit#L6)),
    which gets its own code, `storage-full`.

### 2.3 Deviations written now

This plan differs from the change docs in these places. Each is written
now in the `## Deviations` section of the doc that owns the criterion or
the design. A row that depends on an owner answer says so.

Shop change (owns `SH-*`, "Images" and "How a client reaches another
person's shop"):

- SH-1, SH-2 and "Images": the fallback is used (Q1 (a)), with the probe
  numbers. The browser re-encodes and makes the thumbnail; the node checks.
- "Images", the metadata rule: the node refuses every segment or chunk
  that is not on a short allowed list (D-D2-2), not only the three EXIF
  places the doc names. XMP also holds GPS positions.
- SH-17: the time limit is 2 seconds (`DEFAULT_SOURCE_TIMEOUT_MS`), not 10
  (point 1).
- SH-18: `intent.image-put` takes one `thumb_part`, not `thumb_parts`, and
  stores with `put-blob`, not `open-upload` (D-D2-4). A blob is deleted
  only when no row names its hash (point 2).
- New refusal codes (section 6.11): `image-part-unknown`,
  `images-too-many`, `image-not-found`, `shop-method-not-allowed`,
  `shop-answer-too-large`, `shop-unreachable`.
- With Q2 (c): a merged hit carries `shop_address` and the first
  image's `thumb_hash` from D2 (part of SH-14, early).
- With Q5 (a): images are not in the `catalog` backup bundle.

Added in fix round 1 of the plan review (shop change):

- "Images", the metadata rule: nothing may follow a JPEG's `EOI` or a
  PNG's `IEND`; a JPEG `APP0` must be JFIF with no embedded thumbnail;
  a JPEG `APP2` must be an ICC profile. An ICC profile can hold text tags,
  and the node accepts this on purpose.
- "Images", the metadata rule (fix round 2): a JPEG `APP14` is allowed
  only as the 12-byte `Adobe` block.
- SH-2: a thumbnail is always JPEG.
- SH-3 and "Images": with Q6 (a), `shop.image` answers at most 256 KiB per
  call, not 512 KiB (inside the doc's "at most").
- SH-3: the client trusts only the hash, and bounds its read loop by the
  signed size.
- SH-18: the Hub uploads images one after the other, with one retry on
  `image-part-unknown`; a row can hold both roles.
- New code `storage-full` (the blob store is full).
- SH-14, early: with Q2 (c), the hit's photo loads on a tap. In the shop
  doc, this row changes the earlier row that was written for Q2 (a).

Added in fix round 1 of the plan review (intents change):

- IN-15: `shop.image` reads the `intents` row of each candidate owner on
  every call, and answers only when that row is an active offering whose
  current version names the hash. The `shown` flag is a hint only. This
  replaces "one row read" with "one row, plus one `intents` row per
  candidate owner, at most 8". It also replaces the earlier D2 row
  "IN-15: a thumbnail is served with its image".
- IN-15: the owner update adds entries before the version is stored and
  removes them after; the import runs the same update.
- "Read only": `shop.image` creates no collection, and reads the owner
  rows with a plain `get` (fix round 2).
- IN-15 (fix round 2): the backup import refuses a row whose `status`
  differs from its signed payload's, so the serving check reads a status
  that always matches the record.
- "Cost of one call": a read at an offset decrypts from byte 0, so the
  last part of a 2 MB image costs a 2 MB decrypt.

The Q2 privacy cost (the Hub contacts a node that a stranger named) is
owned by the shop doc's SH-14 row above, because SH-14 and SH-17 are the
shop doc's.

Recorded with the owner's answers (2026-12-01): a short block in each
change doc's `## Deviations` says that the owner chose Q1 (a), Q2 (c),
Q3 (a), Q4 (a), Q5 (a) and Q6 (a). So every row above that names one of
these answers now holds, and the shop doc's earlier SH-14 row for Q2 (a)
does not.

Intents change (owns IN-14 to IN-16):

- IN-16: with Q3 (a), the listing editor has an optional shop address
  field. `roymctl roym address` prints the value.
- IN-16: `conversation_address` gets the same 256-byte limit as
  `shop_address` (backlog row "`conversation_address` has no length
  limit", target D2).
- IN-15: a thumbnail row's owners are the same as its image's. A
  `shop.image` for a hash with no shown owner answers `image-not-found`.
  (Replaced in fix round 1: see the IN-15 row below.)

## 3. What D2 meets

### 3.1 Criteria

| Criterion | Owner doc | Part | How D2 meets it |
| --- | --- | --- | --- |
| SH-1 | shop | offerings | `IntentPayload.images` (at most 8 `ImageRef`); `intent.image-put` checks the type from the first bytes (`image-type`), the size and each side (`image-too-large`), and the metadata (`image-metadata`). Storefront images are D3b. |
| SH-2 | shop | all | The Hub makes one thumbnail per image (Q1 (a)); the node checks it with the same rules and the 32,768-byte limit; `thumb_hash` is signed in the record. |
| SH-3 | shop | all | `shop.image` answers one part of at most 262,144 bytes (Q6 (a)) by hash and offset. The client hashes the joined bytes and shows nothing on a mismatch (Hub helper; Rust test in `roym_shop_e2e`). With Q2 (c) the Hub shows it on a hit after a tap. |
| SH-17 | shop | `shop.image` | `directory.shop-call` with the allowed-method table, a 2-second limit and a 768 KiB cap. |
| SH-18 | shop | all | `intent.image-part`, `intent.image-put`, `intent.image-get`; `intent.set` refuses an unknown or differing reference (`image-unknown`). |
| IN-14 | intents | all | `catalog::api::WIRE_REACHABLE` with `shop.image`; `invoke` uses `admit::admit`; the probe test reads the table, from a verified and an anonymous caller. |
| IN-15 | intents | `shop.image` | One row read by hash, then the `intents` row of each candidate owner (at most 8); served only when that row is an active offering whose current version names the hash; no collection created on the wire path; read with `open-download` up to the stored size; unknown input fields ignored. |
| IN-16 | intents | the rest | `ProfilePayload.shop_address`; the profile screen field; `intent.set` copies it from the input or the profile and refuses an offering with none (`shop-address-required`). |
| Intents task "the Hub's note next to `active`" | intents | all | One sentence next to the status in the editor. |

Not in D2: SH-4 (the directory's stored thumbnail, D4), SH-1 for the
storefront (D3b), SH-17 for `shop.resolve` and `shop.browse` (D3b, D4),
IN-15 for those two methods.

### 3.2 `SCHEMA_VERSION` (IN-17)

The rule of the D1 plan, section 3.3: a service bumps when a stored row
changes its shape, or when a stored row is keyed by a derived id that
changes value.

| Service | Today | D2 | Why |
| --- | --- | --- | --- |
| `catalog` | 7 ([app.rs:28](../../../../crates/roym_catalog/src/app.rs#L28)) | 8 | two new collections, `intent_images` and `image_parts`; the `intents` row gains `thumb_hash` and `image_hashes`; the record gains `images` |
| `profile` | 3 ([app.rs:26](../../../../crates/roym_profile/src/app.rs#L26)) | 4 | the stored profile record gains `shop_address` (IN-17 names `profile` for D2) |
| `directory` | 8 | — | stored envelopes still parse: `images` is optional, and no column or index changes |
| `transaction` | 11 | — | the offering versions in `as_listed` rows still parse; no row changes |
| `scheduling`, `conversation`, `web` | — | — | nothing stored changes |

### 3.3 The size probe

Section 2.1, Q1, has the result and the choice. The probe program is not
committed: it was built outside the repository, and task.md asks only that
the plan report it. Step S10 measures the real components.

## 4. Behaviour-change audit

**Wire changes (between nodes).**

- The intent payload gains `images` (optional, at most 8). A want with
  `images` is refused (`field-not-for-kind`, field `images`).
- A verifier also refuses a payload whose `conversation_address` is over
  256 bytes (today: only "not empty").
- `catalog` answers one method off the node: `shop.image` (`Open`). Every
  other `catalog` method still answers `-32013`, with the same message.
- The profile payload gains `shop_address` (optional, at most 256 bytes).
- A merged hit carries `shop_address` and `thumb_hash` (Q2 (c)).
- **New outbound calls from the buyer's node.** A tap on "Show photo"
  makes Alice's node call the node named in a hit's `shop_address`, which
  a stranger chose. That node learns that Alice's node looked, and when.
  No call is made before the tap (Q2 (c)).

**Local method changes.**

- New: `intent.image-part`, `intent.image-put`, `intent.image-get`
  (owner-only, through the `intent.` row), `directory.shop-call`
  (owner-only, through the `directory.` row).
- `intent.set` takes `images`; refuses `image-unknown` and
  `images-too-many`; refuses an offering with no `shop_address` in the
  input or the profile (`shop-address-required`). A want needs none.
- `intent.set` and `intent.withdraw` add owner entries for new image
  hashes before they store the version, and remove entries for dropped
  hashes after it, then delete an image that no record names any more.
- `catalog.import` (the backup restore) also updates the image owners of
  each record it writes. Before D2 it wrote only `intents` rows. A restore
  that makes an offering withdrawn, or drops an image, stops `shop.image`
  from serving that image. The import also refuses a bundle row whose
  `status` differs from its signed payload's (today it checks only
  `kind`).
- `intent.image-part` and `intent.image-put` answer `storage-full` when the
  service's blob storage is full.
- `intent.list` items carry `thumb_hash` (the first image's thumbnail).
- `profile.set` takes `shop_address`; when absent, it keeps the stored
  value (as for `conversation_address`).
- `roymctl roym address` prints a second id: the `catalog` service id.

**Visible behaviour changes (Hub).** The profile screen has a shop
address field. The listing editor has an images section, a shop address
field, and the note next to "Active". The list of listings shows each
listing's first image. A search result has a "Show photo" button that
loads its first image (Q2 (c)). An offering saved with no shop address anywhere is refused with a
message that says where to add it.

**Stays the same.** Every other method and code; the deal flow, agree as
listed and its built terms (the golden file does not change, because
`images` is left out of the JSON when empty); directory search and its
filters; the publication limit; the record forward; every Fluent key that
exists today; the page's security policy.

## 5. Decisions this plan makes

Decisions recorded in change docs or task.md are followed, not asked
again: the limits (8 images, 2,000,000 bytes each, 32,768 per thumbnail,
task.md Q3), the admit table on `catalog` (task.md Q5), `directory` makes
the outbound call (shop doc Q4), `shop_address` signed in each offering
and filled from the profile (intents Q6), active offerings only (intents
Q5).

### D-D2-1. The fallback path (Q1 (a))

The browser re-encodes and makes the thumbnail. The node checks and
stores the bytes it receives, unchanged. So the stored image's hash is the
hash of what the browser sent, and the node needs no image library.

### D-D2-2. The header check: one walk, an allowed list

`roym_core::image::scan(bytes) -> Result<Scanned, ImageError>` reads the
type from the first bytes, walks the whole file, and returns
`{media_type, width, height}`. It refuses anything not on the list below,
so a new kind of metadata is refused before anyone knows about it.

| Type | First bytes | Width and height from | Allowed | Refused (examples) |
| --- | --- | --- | --- | --- |
| `image/jpeg` | `FF D8 FF` | the first SOFn segment (`C0`–`C3`, `C5`–`C7`, `C9`–`CB`, `CD`–`CF`) | SOI, EOI, `APP0` only as `JFIF\0` with a zero-size thumbnail, `APP2` only as `ICC_PROFILE\0`, `APP14` only as the 12-byte `Adobe` block, DQT, DHT, DRI, SOFn, SOS and its scan data, RSTn | `APP1` (EXIF and XMP), `APP0` `JFXX` or with a thumbnail, `APP2` `MPF\0` (a second picture) or FlashPix, `APP14` that is not the `Adobe` block or is longer, `APP3`–`APP13`, `APP15`, COM |
| `image/png` | `89 50 4E 47 0D 0A 1A 0A` | `IHDR` (must be first) | `IHDR`, `PLTE`, `IDAT`, `IEND`, `tRNS`, `cHRM`, `gAMA`, `iCCP`, `sBIT`, `sRGB`, `bKGD`, `pHYs` | `eXIf`, `tEXt`, `zTXt`, `iTXt`, `tIME`, `acTL`, any other |
| `image/webp` | `RIFF` + size + `WEBP` | `VP8 ` frame header, `VP8L` header, or `VP8X` canvas size | `VP8 `, `VP8L`, `VP8X`, `ALPH`, `ICCP` | `EXIF`, `XMP `, `ANIM`, `ANMF`, any other |

Rules for the walk:

- Every length is checked against the bytes left before it is used. A
  segment or chunk that runs past the end, a missing end marker (`EOI`,
  `IEND`), a RIFF size that does not match, or no width and height, is
  `image-type` ("not a readable JPEG, PNG or WebP").
- **Nothing may follow the end.** `EOI` must be the last two bytes of a
  JPEG, and `IEND` the last chunk of a PNG. Any byte after it is
  `image-metadata` with `data.segment: "trailing"`. A phone can append a
  second picture (with its own EXIF) after the first one's `EOI`. WebP is
  covered by the RIFF size rule.
- **A JPEG `APP0` is allowed only as JFIF with no thumbnail:** the segment
  starts with `JFIF\0`, and its two thumbnail size bytes (`Xthumbnail`,
  `Ythumbnail`) are 0. A `JFXX` extension, or a JFIF thumbnail, is
  `image-metadata` (`"APP0"`): a thumbnail inside it can be a JPEG with
  its own EXIF.
- **A JPEG `APP2` is allowed only as an ICC profile:** the segment starts
  with `ICC_PROFILE\0`. Any other `APP2` (the Multi-Picture Format
  `MPF\0`, which points at a second picture such as a depth map, or
  FlashPix) is `image-metadata` (`"APP2"`).
- **A JPEG `APP14` is allowed only as the Adobe block:** the segment's
  length field is exactly 14 (the 2 length bytes and 12 data bytes), and
  its data starts with `Adobe`. Any other `APP14` is `image-metadata`
  (`"APP14"`): an `APP14` can hold up to 65,533 bytes of any data.
- **An ICC profile is accepted on purpose,** in a JPEG `APP2`, a PNG
  `iCCP` and a WebP `ICCP`. A profile can hold text tags (for example the
  profile's name or a copyright line). Browsers write standard profiles,
  and a colour profile is needed to show the colours right, so the node
  does not parse the profile.
- A JPEG's scan data is skipped byte by byte to the next marker that is
  not `FF 00` and not `RSTn`; then the walk goes on, so a segment after a
  scan (in a progressive JPEG) is checked too.
- Width or height of 0, or over 4,096 (`MAX_IMAGE_SIDE`), is
  `image-too-large` for an image. For a thumbnail the side limit is 512
  (`MAX_THUMB_SIDE`).
- PNG chunk CRCs are not checked: the walk is about structure and
  metadata, and a viewer's decoder checks the CRC.
- The function is pure, allocates nothing beyond its result, and runs in
  one pass. About 300 lines in `roym_core/src/image/scan.rs`.
- **The list is not widened for one browser.** Step S8 records which
  segments each browser engine writes (D-D2-9, `prepare.ts`). If an engine
  writes a segment that the list refuses, the Hub removes that segment
  before the upload, and the node's list stays as it is.

Rejected: the shop doc's list of three EXIF places. A phone's XMP block
(`APP1` with an XMP header, PNG `iTXt`, WebP `XMP `) also holds the GPS
position, and an allowed list needs no update when another kind appears.

### D-D2-3. The types

In `roym_core/src/image.rs` (new):

```rust
pub const MAX_IMAGES: usize = 8;
pub const MAX_IMAGE_BYTES: u64 = 2_000_000;
pub const MAX_THUMB_BYTES: u64 = 32_768;
pub const MAX_IMAGE_SIDE: u32 = 4_096;
pub const MAX_THUMB_SIDE: u32 = 512;
pub const IMAGE_PART_BYTES: usize = 524_288;   // 512 KiB, one upload part
pub const MAX_IMAGE_PARTS: usize = 4;          // 4 x 512 KiB >= 2,000,000
pub const READ_PART_BYTES: usize = 262_144;    // 256 KiB, one read part (Q6 (a))
pub const MAX_SERVE_CHECKS: usize = 8;         // owner rows `shop.image` reads at most
pub const MAX_ALT_LEN: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    #[serde(rename = "image/jpeg")] Jpeg,
    #[serde(rename = "image/png")] Png,
    #[serde(rename = "image/webp")] Webp,
}

/// One image an offering names, under the owner's signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRef {
    pub hash: String,        // 64 lowercase hex, SHA-256 of the stored bytes
    pub media_type: MediaType,
    pub width: u32,          // 1..=MAX_IMAGE_SIDE
    pub height: u32,
    pub bytes: u64,          // 1..=MAX_IMAGE_BYTES
    pub thumb_hash: String,  // 64 lowercase hex
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alt: String,         // 0..=MAX_ALT_LEN bytes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<LangTag>, // the language of `alt`; required when `alt` is not empty
}

pub struct Scanned { pub media_type: MediaType, pub width: u32, pub height: u32 }

pub enum ImageError { NotAnImage, TooLarge, Metadata(&'static str) }
pub fn scan(bytes: &[u8]) -> Result<Scanned, ImageError>;
pub fn is_hash(s: &str) -> bool;   // 64 lowercase hex
```

`ImageError::Metadata` names the segment or chunk (for example `"APP1"`,
`"eXIf"`), which goes into `error.data.segment`.

On `IntentPayload`
([intent.rs:172](../../../../crates/roym_core/src/intent.rs#L172)), after
`deal_terms`:

```rust
/// The offering's images, first one first. Offerings only.
#[serde(default, skip_serializing_if = "Vec::is_empty")]
pub images: Vec<ImageRef>,
```

The kind table ([kind.rs:20](../../../../crates/roym_core/src/intent/kind.rs#L20))
gains `("images", !payload.images.is_empty())` for a want.

`IntentPayload::validate_images` (in `intent/images.rs`, new), called from
the `Offer` arm of `validate`
([intent.rs:404](../../../../crates/roym_core/src/intent.rs#L404)):
more than 8 → `ImagesTooMany` (`images-too-many`); then, with a message and
no code (the record rule of
[intent.rs:348](../../../../crates/roym_core/src/intent.rs#L348)): a hash or
thumbnail hash that is not 64 lowercase hex, width or height 0 or over
4,096, `bytes` 0 or over 2,000,000, `alt` over 512 bytes, `alt` not empty
with no `lang`, a duplicate `hash` in the list (`ImageRefShape(String)`
with the reason). A `lang` that is present is checked as every tag is. An
image with no alt text needs no `lang`, so a client never has to invent
one. The Hub sends the offering's `lang` with any alt text it sends.

`validate_common` ([intent.rs:422](../../../../crates/roym_core/src/intent.rs#L422))
adds `conversation_address.len() > person::MAX_ADDRESS_LEN`
([person.rs:19](../../../../crates/roym_core/src/person.rs#L19), 256) as
`ConversationAddressTooLong`, a message only.

On `ProfilePayload` ([person.rs:33](../../../../crates/roym_core/src/person.rs#L33)),
after `conversation_address`:

```rust
/// The routing service id of this person's `catalog`. Their offerings
/// copy it, so another node can read their shop.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub shop_address: Option<String>,
```

`ProfilePayload::validate` refuses an empty or over-256-byte value
(`PersonError::ShopAddress`).

In `roym_core/src/method/shop.rs` (new; the module comment says, as
`method/directory.rs` does, that its wire types never use
`deny_unknown_fields`):

```rust
pub struct ImagePartInput { pub data: String }                 // base64url, <= 524,288 bytes decoded
pub struct ImagePartOutput { pub part_hash: String, pub bytes: u64 }
pub struct ImagePutInput { pub parts: Vec<String>, pub thumb_part: String }
pub struct ImagePutOutput {                                     // an ImageRef with no alt and lang
    pub hash: String, pub media_type: MediaType, pub width: u32, pub height: u32,
    pub bytes: u64, pub thumb_hash: String,
}
pub struct ImageReadInput { pub hash: String, #[serde(default)] pub offset: u64 }
pub struct ImageReadOutput {
    pub hash: String, pub media_type: MediaType, pub bytes: u64,
    pub offset: u64, pub data: String, pub done: bool,          // data: base64url, <= READ_PART_BYTES decoded
}
pub struct ShopCallInput { pub shop_address: String, pub method: String, pub input: Value }

/// The `shop.*` methods a buyer's node may call, with each answer's cap.
pub const SHOP_CALL_METHODS: &[(&str, usize)] = &[("shop.image", 768 * 1024)];
```

`ImagePartInput`, `ImagePutInput` and `ShopCallInput` are local inputs and
keep `deny_unknown_fields` (each is declared in the method's own crate if
it needs it; the shapes above are the contract). `ImageReadInput` is read
by both `intent.image-get` (local) and `shop.image` (wire), so it ignores
unknown fields (OF-18).

### D-D2-4. Storage in `catalog`

Two new collections. Only the two upload methods create them, with
`ensure_coll`
([app.rs:45](../../../../crates/roym_catalog/src/app.rs#L45)). A read
method (`shop.image`, `intent.image-get`) never creates a collection: it
maps `collection-not-found` to `image-not-found` (section 2.2, point 16).
So a stranger's call never runs a schema write.

```text
image_parts/<part_hash>   { hash, bytes, created_at_secs }
intent_images/<hash>      { hash, media_type, bytes, width, height,
                            thumb_of: Option<hash>,          // role 1: the thumbnail of that image
                            thumb_hash: Option<hash>,        // role 2: an image with that thumbnail
                            owners: [ { intent_id, shown } ], // `shown` is a hint only (D-D2-5)
                            created_at_secs }
```

**One row can have both roles.** An image that is already small can give
the same bytes as its thumbnail, so `hash == thumb_hash`. Bytes stored as
a thumbnail can later be uploaded as a full image. So a row has two
optional roles, and every write **merges** a role into an existing row; it
never replaces a role that is set. The owner update removes duplicate
hashes from its list before it writes, so a row shared by both roles is
written and deleted once.

**Blob store errors.** `quota-exceeded` from `put_blob` answers
`storage-full` (`invalid_params` with `data.code`). `not-found` from
`get_blob` for a part whose `image_parts` row exists answers
`image-part-unknown` (the part blob is gone, so the client uploads it
again).

`intent.image-part { data }`:

1. Decode `data` (base64url). Empty or over 524,288 bytes → `image-too-large`
   with `data.image: "part"`; not base64url → `invalid_params`, no code.
2. `put_blob(bytes)` → `part_hash`. Write the `image_parts` row. Answer
   `{ part_hash, bytes }`.

`intent.image-put { parts, thumb_part }`:

1. `parts` has 1 to 4 hashes, and each, and `thumb_part`, has an
   `image_parts` row → else `image-part-unknown`. The sum of the rows'
   `bytes` over 2,000,000 → `image-too-large` (`data.image: "full"`),
   before any blob is read. The thumbnail row over 32,768 →
   `image-too-large` (`data.image: "thumb"`).
2. Read each part with `get_blob` and join them (at most 2,000,000 bytes
   in memory). Read the thumbnail part.
3. `image::scan` each, with its side limit. Errors map to `image-type`,
   `image-too-large` or `image-metadata`, with `data.image` set to `full` or
   `thumb`. A thumbnail that is not JPEG is `image-type` with
   `data.image: "thumb"` (Q4).
4. `put_blob` the image → `hash`; `put_blob` the thumbnail → `thumb_hash`.
   `put-blob` is enough: an image is at most 2,000,000 bytes, and the WIT
   comment asks for `open-upload` only "beyond a few MB"
   ([blob-store.wit:23](../../../../crates/wit_interfaces/wit/blob-store/blob-store.wit#L23)).
5. Write or merge the `intent_images` row for `hash` (role `thumb_hash`)
   and for `thumb_hash` (role `thumb_of`). When they are the same hash,
   this is one row with both roles. An existing row keeps its `owners`
   (the same image uploaded twice). If the image row already has a
   different `thumb_hash`, the stored one wins: the answer carries it, and
   the new thumbnail's row and blob are not written (or are deleted, if
   nothing else names them).
6. Delete each used `image_parts` row. Delete a part's blob **only when**
   its hash is not `hash`, not `thumb_hash`, and has no `intent_images`
   row (point 2 of section 2.2).
7. Answer `ImagePutOutput`.

`intent.image-get { hash, offset }` reads any `intent_images` row, with or
without owners (the editor shows a draft's image). It answers exactly as
`shop.image` does (D-D2-6), with no owner check. No row, or no collection
→ `image-not-found`.

`image-unknown` in `intent.set` (D-D2-5) compares a reference's
`thumb_hash` with the image row's `thumb_hash` role, so a row that also has
the `thumb_of` role still matches.

Two more limits a person can reach only by calling the methods by hand:
an `image_parts` row that is never joined stays, as the backlog row "An
abandoned image upload stays in `catalog`'s blob store" says.

### D-D2-5. Who owns an image, and when it is shown

`intent.set` checks before it signs (in `intent_ops/checks.rs`,
[checks.rs:12](../../../../crates/roym_catalog/src/app/intent_ops/checks.rs#L12),
or a new `intent_ops/images.rs` if it passes 100 lines): for each
`ImageRef`, the row `intent_images/<hash>` exists, and its `media_type`,
`bytes`, `width`, `height` and `thumb_hash` equal the reference's →
else `image-unknown` with `data.hash`. One row read per image (at most 8).

**The rule: a failure may hide an image or keep a blob, never publish an
image or delete one that is in use.** Two things make this hold.

**1. `shop.image` checks the source of truth on every call** (D-D2-6).
The `intents` row
([intent_ops.rs:42](../../../../crates/roym_catalog/src/app/intent_ops.rs#L42))
already has `kind` and `status` as plain fields. D2 adds
`image_hashes: Vec<String>` with `#[serde(default)]`: every `hash` and
`thumb_hash` of the current version's images, with no duplicates. The
default lets a row written before D2 (on a developer's node) parse as "no
images", so it serves nothing, and it does not fail the call. `shop.image` serves a hash only when
the `intents` row of an owner has `kind: offer`, `status: active`, and
`image_hashes` holds the hash. The owner list only says which rows to
read. So a stale owner entry, from a failed update or from a restore,
can make `shop.image` answer `image-not-found` for an image it should
serve, but never the other way. Saving the offering again repairs it.

**2. The owner update adds before the version is stored, and removes
after.** In `write_version`
([intent_ops.rs:292](../../../../crates/roym_catalog/src/app/intent_ops.rs#L292)),
with `prior` the stored payload (from the `IntentRow.envelope` that
`write_version` already loads) and `next` the new one:

```text
shown = next.kind == Offer && next.status == Active     // the hint
added   = hashes(next)  - hashes(prior)                 // hashes(): images and thumbnails, de-duplicated
kept    = hashes(next)  & hashes(prior)
removed = hashes(prior) - hashes(next)

images::add_owners(host, intent_id, added + kept, shown)   // before: set { intent_id, shown }
persist_offering_records(...)                               // the version and the `intents` row
images::remove_owners(host, intent_id, removed)             // after: drop the entry;
                                                            // a row with no owner and no
                                                            // image_parts row is deleted, then its blob
```

- A failure **before** the version is stored leaves an extra owner entry.
  It serves nothing (check 1) and deletes nothing. The call answers the
  error, and the offering is unchanged.
- A failure **after** the version is stored leaves an entry for a hash
  that the version no longer names. Check 1 stops `shop.image` from
  serving it, and the blob is kept, not deleted. The call answers an
  internal error that says the offering was saved and its old images
  were not removed.
- A later save does not find such a stale entry, because it compares
  only the stored version with the new one. The entry and its blob stay
  until the sweep that the backlog row "An abandoned image upload stays in
  `catalog`'s blob store" describes. The sweep can drop any entry whose
  `intents` row does not name the hash (check 1's test). This costs
  storage, never privacy.
- `intent.withdraw` goes through `write_version` too
  ([intent_ops.rs:448](../../../../crates/roym_catalog/src/app/intent_ops.rs#L448)).
  Its `removed` set is empty (the version still names the images), and
  its `shown` hint becomes false. A withdrawn offering's images stay
  stored (its history still names them, and the editor can show them),
  but check 1 stops `shop.image` from serving them, even if the hint
  update failed.
- **The backup import** ([backup.rs:42](../../../../crates/roym_catalog/src/app/backup.rs#L42))
  recomputes `thumb_hash` and `image_hashes` of each `intents` row from
  the row's verified envelope, and never takes them from the bundle.
  `verify_intent_record`
  ([backup.rs:111](../../../../crates/roym_catalog/src/app/backup.rs#L111))
  already refuses a row whose `kind` differs from the signed payload's
  (`:141`). D2 adds the same check for `status`: a row whose `status`
  differs from the payload's is refused, with the message "intent record
  '<id>' holds a status that differs from its payload" (`invalid_params`,
  no code, as for `kind`). So check 1 reads a `kind` and a `status` that
  always match the signed record. A refusal is chosen over a silent fix,
  as for `kind`: a bundle whose row and record disagree is damaged, and
  the person should know. It
  reads each row that it will replace before its batch. After the batch,
  it runs the same `add_owners` and `remove_owners` for each imported
  record, with the replaced row's payload as `prior`. A hash with no
  `intent_images` row is skipped: the image is not on this node (Q5). The
  import is safe even if this step fails, because of check 1.
- The owner list has no length cap. A withdrawn offering keeps its entry,
  so a cap would stop a person who reuses one photo in many offerings
  over time. Instead `shop.image` reads at most `MAX_SERVE_CHECKS` (8)
  `intents` rows per call, the entries with `shown: true` first.
- The read, change and write of `owners` is not fenced. The backlog row
  "Three read-modify-write sequences … are unfenced" already names this
  sequence.
- The `intents` row also gains `thumb_hash: Option<String>` (the first
  image's thumbnail) for `intent.list`.

### D-D2-6. `shop.image` reads in parts

`shop.image { hash, offset }`, rule `Open`:

1. `hash` is not 64 lowercase hex → `invalid_params`, no code.
2. Read the one row `intent_images/<hash>`. No row, or no collection →
   `image-not-found` (`invalid_params` with `data.code`, the convention of
   [forward.rs:31](../../../../crates/roym_conversation/src/app/forward.rs#L31)).
   No `ensure_coll` call on this path.
3. Take the row's owners, the entries with `shown: true` first, and read
   the `intents` row of at most `MAX_SERVE_CHECKS` (8) of them, in turn.
   Stop at the first row with `kind: offer`, `status: active`, and the hash
   in `image_hashes` (D-D2-5, check 1). None → `image-not-found`. A
   thumbnail needs no special case: its hash is in `image_hashes` too.
   - **The read is a plain `AppDataLayer::get(INTENTS, intent_id)`, with
     no `ensure_*` call.** The existing reader `load_intent_row`
     ([intent_ops.rs:53](../../../../crates/roym_catalog/src/app/intent_ops.rs#L53))
     starts with `ensure_intents`, which creates the collection and its
     indexes ([app.rs:61](../../../../crates/roym_catalog/src/app.rs#L61)),
     so `shop.image` must not use it. `collection-not-found` or a missing
     row is skipped, as an owner that does not serve.
   - **The row is parsed into a small view, not `IntentRow`.**
     `IntentRow` stays private to `intent_ops.rs`
     ([intent_ops.rs:42](../../../../crates/roym_catalog/src/app/intent_ops.rs#L42)).
     `shop_ops.rs` declares
     `#[derive(Deserialize)] struct ServeView { kind: IntentKind, status:
     IntentStatus, #[serde(default)] image_hashes: Vec<String> }`, which
     reads only these three fields of the row's JSON (serde ignores the
     others). The decision is a pure function
     `owner_serves(&ServeView, hash) -> bool`, with its own unit tests. A
     row that does not parse is skipped, so a damaged row hides an image
     and never fails the call with an internal error.
4. `offset > bytes` → `invalid_params`, no code. `offset == bytes` answers
   an empty `data` with `done: true`.
5. `open_download(hash, offset)` and read until `min(READ_PART_BYTES,
   bytes - offset)` bytes are read (`read` may return fewer than asked).
   A blob that ends early → `internal_error`.
6. Answer `{ hash, media_type, bytes, offset, data, done }`, with `done`
   true when `offset + read == bytes`.

The answer is at most about 350 KB of JSON (262,144 bytes as base64url is
349,526 characters), under the 768 KiB cap (Q6 (a)).

**Cost of one call** (this corrects the intents doc's "Cost of one call",
as a deviation): one `intent_images` row read, at most 8 `intents` row
reads (usually 1), and a decrypt of `offset + 262,144` bytes, because the
blob store decrypts from byte 0
([download_session.rs:12](../../../../crates/data_blob/src/object_store_impl/download_session.rs#L12)).
The last part of a 2,000,000-byte image costs a 2 MB decrypt. A full read
of that image in 8 calls decrypts about 9 MB in all.

### D-D2-7. `directory.shop-call`

In a new file `crates/roym_directory/src/app/shop_call.rs`. Owner-only:
it is not in `directory`'s admit table
([api.rs:35](../../../../crates/roym_directory/src/api.rs#L35)), so
`admit::admit` refuses it off the node.

```text
shop_call(host, ShopCallInput { shop_address, method, input }):
    cap = SHOP_CALL_METHODS.find(method) else -> shop-method-not-allowed   (no call made)
    shop_address empty or > 256 bytes -> invalid_params
    raw = host.call(CallTarget::Service(shop_address),
                    services::CATALOG.interface, "invoke",
                    [ {"method": method, "params": input} ],
                    CallOptions { idempotent: true,
                                  timeout_ms: Some(DEFAULT_SOURCE_TIMEOUT_MS), .. })
          on Err(e) -> shop-unreachable, data.reason = map_proxy_error(&e)
    raw.len() > cap -> shop-answer-too-large                                (before parsing)
    remote_reply::<Value>(&raw)   // the result, or the remote error, unchanged
```

- It reuses `remote_reply`
  ([client_sources.rs:69](../../../../crates/roym_directory/src/app/client_sources.rs#L69);
  made `pub(in crate::app)`) and the query library's `map_proxy_error`
  ([gather.rs:150](../../../../crates/roym_federated_query/src/gather.rs#L150)),
  so `data.reason` uses the words a directory source already uses
  (`timed-out`, `not-found`, `refused`, …).
- It checks nothing in the answer. The client checks the hash.
- It stores nothing.

### D-D2-8. Where `shop_address` comes from

- `profile.set` takes `shop_address: Option<String>`
  ([profile_ops.rs:36](../../../../crates/roym_profile/src/app/profile_ops.rs#L36)).
  When it is absent, the stored profile's value is kept, as
  `parse_and_validate_payload` does for the conversation address (`:135`).
- `catalog`'s `address_from_profile`
  ([intent_ops.rs:69](../../../../crates/roym_catalog/src/app/intent_ops.rs#L69))
  becomes `addresses_from_profile`, returning both addresses from the one
  `profile.get` call it makes today.
- `build_payload` (`:334`) fills `shop_address` from the input, else the
  profile, for an offering. An offering with neither →
  `shop-address-required`, with the message "add your shop address to your
  profile (roymctl roym address prints it)". A want gets none (the kind
  table refuses one).
- `roymctl roym address` prints two new lines, right after the
  conversation id and its hint
  ([address.rs:27](../../../../apps/roymctl/src/commands/roym/address.rs#L27)
  and `:28`), and before the Hub host line (`:29`):

  ```text
  conversation service id: <id>
    paste this into profile.set as `conversation_address`
  catalog service id (shop address): <id>
    paste this into profile.set as `shop_address`
  Hub gateway host:        <host>
  ```

  The id is found with the existing `find_roym_service(&svcs, "catalog")`
  ([address.rs:38](../../../../apps/roymctl/src/commands/roym/address.rs#L38)).
  A script reads each line by its fixed prefix, never by its position.

### D-D2-9. The Hub's image path

New files under `crates/roym_web/ui/src/images/`:

- `prepare.ts` — the browser part (not unit-testable in jsdom):
  `createImageBitmap(file)` (applies the photo's rotation), draw to a
  canvas scaled so the longer side is at most 2,048 pixels, `toBlob` as
  JPEG at 0.85, then 0.7, then 0.5, until it is at most 2,000,000 bytes;
  the thumbnail the same way with the longer side at most 320 pixels and a
  limit of 32,768 bytes. A file that the browser cannot decode, or that
  stays too large, gives a message and is not uploaded.
  **Check each engine once (step S8).** Run `prepare.ts` on the story's
  photo in Chromium, Firefox and WebKit (a one-off Playwright run with
  the `firefox` and `webkit` projects added for that run; today
  [playwright.config.ts:29](../../../../crates/substrate/tests/e2e/playwright.config.ts#L29)
  has only `chromium`). Record the segments of each output in this plan
  (section 7.2). If an engine writes a segment that D-D2-2 refuses, add a
  small JPEG segment filter (`images/strip.ts`, pure, unit-tested) that
  drops that segment before the upload. The node's list does not change.
- `upload.ts` — split into parts of 524,288 bytes (`splitParts`, pure),
  call `intent.image-part` for each in turn, then `intent.image-put`.
  **Images are uploaded one after the other, never in parallel**, so two
  uploads of the same photo never share a part at the same time. On
  `image-part-unknown` from `intent.image-put` (for example a retry after
  the first call was stopped, when the node had already joined and
  deleted the parts), `upload.ts` uploads all parts again **once** and
  calls `intent.image-put` again. The image row from the first try still
  exists, so the second `put` keeps its owners and answers the same
  reference.
- `read.ts` — `readImage(fetchPart, hash, expectedBytes)`. It reads from
  another person's node, so it trusts no field of an answer except the
  bytes, which it hashes. `expectedBytes` is the signed `bytes` for a full
  image, and 32,768 (`MAX_THUMB_BYTES`) for a thumbnail. It calls
  `fetchPart(offset)` and stops with `null` when:
  - the number of calls passes `ceil(expectedBytes / 262,144) + 1`
    (a thumbnail needs one call);
  - a part is empty and `done` is false;
  - an answer's `offset` is not the offset asked for, or its `hash` is not
    the hash asked for;
  - a part decodes to more than 262,144 bytes (`READ_PART_BYTES`);
  - an answer's `bytes` is over `expectedBytes`, or, for a full image, not
    equal to it;
  - the total passes `expectedBytes`, or `done` is true while the total is
    not the answer's `bytes`.
  Then it hashes the joined bytes with `crypto.subtle.digest` and returns a
  `data:` URL only when the hex digest equals `hash`; else `null`. **The
  type in the `data:` URL is never taken from the answer.** A full image
  uses the signed `media_type` of its `ImageRef`; a thumbnail is always
  `image/jpeg` (Q4). Two fetchers: `localPart(hash)` (`intent.image-get`)
  and `shopPart(shopAddress, hash)` (`directory.shop-call`).
- `codec.ts` — base64url to bytes and back, hex of a digest (pure).

Changes to existing files:

- `listings/editor.ts`: `ListingForm` gains `images: ImageRef[]` and
  `shop_address: string` (next to `conversation_address`,
  [editor.ts:102](../../../../crates/roym_web/ui/src/listings/editor.ts#L102));
  `buildSetListingParams` (`:336`) sends both when set.
- `listings/images_section.ts` (new): the editor block: "Add image" (a
  file input, `accept="image/jpeg,image/png,image/webp"`), one row per
  image with its thumbnail, an alt text field and "Remove"; at most 8.
- `listings/shop_fields.ts` (new): the shop address field (label, input
  `.listing-shop-address-input`, its value in the form) and the note next
  to the status. `screens/listings.ts` only mounts it.
- `screens/listings.ts` (793 lines): **the first commit of step S8**, on
  its own, moves `buildVerifyBox`
  ([listings.ts:745](../../../../crates/roym_web/ui/src/screens/listings.ts#L745))
  to `listings/verify_box.ts`, with no other change. Then the editor mounts
  the images block and `shop_fields.ts`; `listingRow`
  ([listings.ts:141](../../../../crates/roym_web/ui/src/screens/listings.ts#L141))
  shows `thumb_hash` through `readImage(localPart)`. A missing image shows
  the text "Image missing".
- `screens/profile.ts`: a shop address field after the conversation
  address ([profile.ts:25](../../../../crates/roym_web/ui/src/screens/profile.ts#L25)),
  sent in `profile.set` (`:68`).
- Q2 (c): `directory/search.ts`'s `MergedHit` gains `shop_address?`
  and `thumb_hash?`; `renderHitCard`
  ([directory.ts:363](../../../../crates/roym_web/ui/src/screens/directory.ts#L363))
  shows a "Show photo" button when both are set. A tap disables the
  button, reads the thumbnail through `readImage(shopPart(...))`, and shows
  the image or "Photo not available". No call is made before the tap. The
  result is cached by hash for the session (`images/cache.ts`, a `Map`),
  so a second tap on the same photo makes no call.

The Hub never shows bytes it has not hashed, also for its own images, so
one code path serves both.

### D-D2-10. The admit table of `catalog`

In `crates/roym_catalog/src/api.rs`:

```rust
/// The one method another node may call: a read of an image that a current,
/// active offering names. Everything else here is the owner's own.
pub const WIRE_REACHABLE: &[(&str, WireRule)] = &[("shop.image", WireRule::Open)];
```

`invoke` ([app.rs:74](../../../../crates/roym_catalog/src/app.rs#L74))
changes `admit::require_internal` to
`admit::admit(host, api::WIRE_REACHABLE, &req.method)`, as `directory`
does ([app.rs:218](../../../../crates/roym_directory/src/app.rs#L218)).
`shop.image` is added to the `service_methods!` table
([api.rs:26](../../../../crates/roym_catalog/src/api.rs#L26)) with the new
image methods.

## 6. Step-by-step changes

Each step builds, and its named tests pass, at its end. The whole Rust
workspace builds from the end of S6; `npm test` passes from S8; Playwright
from S9.

### 6.0 Step S0 — Start on the existing branch

- `git switch feat/m08d-d2-images && git pull`. The branch exists, so do
  not create it. If `main` has moved since `2e12d787`, merge `main` into
  the branch first.
- Check the line numbers of this plan again on that tree (the links were
  checked on `2e12d787`; only commits after it can move them).
- Record the "before" sizes (section 7.4) in one `target/` folder.

### 6.1 Step S1 — The header check (`roym_core`)

**Commit:** `feat(roym-core): check an image's type, size and metadata`.

- `roym_core/src/image.rs` with the constants, `MediaType`, `ImageRef`,
  `Scanned`, `ImageError`, `is_hash` (D-D2-3), and `pub mod image;` in
  `lib.rs`.
- `roym_core/src/image/scan.rs` with `scan` (D-D2-2): one private function
  per format (`scan_jpeg`, `scan_png`, `scan_webp`), each under 100 lines.
- `roym_core/src/image/tests.rs`: the rows of section 7.1, with small
  byte arrays built in the test (a helper writes a JPEG segment, a PNG
  chunk or a RIFF chunk from its name and bytes), and three real files of a
  few hundred bytes each under `src/image/tests/` (a JPEG, a PNG and a
  WebP drawn by the project, each 2 × 2 pixels).
- At its end: `cargo nextest run -p syneroym-roym-core image::`.

### 6.2 Step S2 — The record and the profile fields (`roym_core`)

**Commit:** `feat(roym-core): name images in an offering`.

- `IntentPayload.images`, the kind table row, `validate_images` in
  `intent/images.rs`, `IntentError::ImagesTooMany` (`images-too-many`) and
  `ImageRefShape`, `ConversationAddressTooLong` (D-D2-3).
- `ProfilePayload.shop_address` and its check.
- `roym_core/src/method/shop.rs` with the types and `SHOP_CALL_METHODS`.
- Port the core's own literals: `images: Vec::new()` in
  `as_listed/tests.rs` (2), `intent/as_listed/tests.rs`, `intent/tests.rs`
  (2), `record/tests/wire_words.rs`; `shop_address: None` in the 4
  `ProfilePayload` literals of `person.rs` (`profile_ops.rs` is S4).
- Unit tests: `intent/tests/images.rs` and `person.rs` rows (section 7.1).
- At its end: `cargo nextest run -p syneroym-roym-core`. The golden terms
  test passes with an unchanged file.
- The crates that build `IntentPayload` or `ProfilePayload` literals do
  not build until S3 to S6 port them.

### 6.3 Step S3 — `catalog`: upload, storage, owners, `shop.image`

**Commit:** `feat(roym-catalog): store images and serve them by hash`.

- `app/image_ops.rs` (new): `image_part`, `image_put`, `image_get`
  (D-D2-4), and the shared part reader `read_part` used by `image_get` and
  `shop.image` (D-D2-6).
- `app/image_ops/owners.rs` (new): `add_owners`, `remove_owners` and
  `hashes(&IntentPayload)` (D-D2-5).
- `app/shop_ops.rs` (new): `shop_image`, `ServeView` and the pure
  `owner_serves` (D-D2-6). The owner read is a plain `AppDataLayer::get`
  with no `ensure_*` call. `app/shop_ops/tests.rs` (new): its unit tests
  (section 7.1). These are the first unit tests inside `catalog`'s crate;
  they need no host (the crate builds an `rlib` for the host too).
- `app/intent_ops/checks.rs`: the `image-unknown` check (or a new
  `intent_ops/images.rs`, if `checks.rs` would pass 100 lines in one
  function).
- `app/intent_ops.rs`: `write_version` calls `add_owners` before and
  `remove_owners` after `persist_offering_records`;
  `IntentRow.thumb_hash` and `IntentRow.image_hashes` (both
  `#[serde(default)]`); `build_payload`
  fills `images` and `shop_address` (with `shop-address-required`) and
  ports its literal; `addresses_from_profile`.
- `app/intent_ops/input.rs`: `SetIntentInput.images`;
  `IntentListItem.thumb_hash`.
- `app/backup.rs` (153 lines): `verify_intent_record` refuses a row whose
  `status` differs from its payload's, next to the `kind` check; the
  import recomputes `thumb_hash` and
  `image_hashes` from each verified envelope, reads the rows it replaces
  before the batch, and runs `add_owners` and `remove_owners` after it
  (D-D2-5). The owner step goes in a helper in `image_ops/owners.rs`, so
  `import` stays under 100 lines.
- `app.rs`: `SCHEMA_VERSION` 8 with its comment; the two collection names;
  `invoke` with `admit::admit`.
- `api.rs`: `WIRE_REACHABLE`; the rows `intent.image-part`,
  `intent.image-put`, `intent.image-get`, `shop.image`.
- At its end: `cargo build -p syneroym-roym-catalog` and `cargo nextest
  run -p syneroym-roym-catalog shop_ops`. Its other tests run from S6, in
  `method_contract` and parity.

### 6.4 Step S4 — `profile`

**Commit:** `feat(roym-profile): keep the shop address`.

- `ProfileSetInput.shop_address`; `parse_and_validate_payload` keeps the
  stored value when the input has none, and ports its literal.
- `SCHEMA_VERSION` 4 with its comment.
- At its end: `cargo build -p syneroym-roym-profile`.

### 6.5 Step S5 — `directory` and the query library

**Commit:** `feat(roym-directory): call another person's shop`.

- `app/shop_call.rs` (new) and its row `directory.shop-call` in `api.rs`
  (D-D2-7). `remote_reply` becomes `pub(in crate::app)`.
- Port `search_ops/tests.rs` (`images: Vec::new()`).
- The query library: port `tests/helpers.rs` (5 literals). For Q2 (c):
  `MergedHit.shop_address: Option<String>` and `thumb_hash:
  Option<String>`, filled in `verify.rs` (next to `can_agree_as_listed`,
  [verify.rs:140](../../../../crates/roym_federated_query/src/verify.rs#L140))
  from the verified payload; a unit test.
- At its end: `cargo nextest run -p syneroym-roym-directory -p
  syneroym-roym-federated-query`.

### 6.6 Step S6 — Port `transaction`, the cross-crate fixtures and the test harnesses

**Commit:** `test(roym): carry a shop address in every saved offering`.

- `transaction`: `tests/as_listed_fixture.rs` (2 literals).
- Parity: `as_listed.rs` (1 literal); `fixtures.rs` `full_offering_params`
  gains `"shop_address": did_for_service("catalog")`; every other offering
  `intent.set` in `catalog.rs`, `intent.rs`, `as_listed.rs`,
  `wire_origin.rs`, `transaction_validation.rs`, `forward_record.rs`,
  `directory_compat.rs`, `deal_fixtures.rs` gets the same key (list with
  `git grep -n '"intent.set"' -- crates/roym_web/tests`).
- `method_contract`: `contract.rs`, `contract_intents.rs`,
  `contract_directory.rs`, `shapes_catalog.rs`, `shapes_directory.rs`.
- Substrate: the 11 `roym_*_e2e.rs` files that save an offering; the
  shared `offering_params` in `roym_directory_e2e.rs:70`. Each uses
  `node.dids["catalog"]` ([roym.rs:206](../../../../crates/substrate/tests/common/roym.rs#L206)).
- Parity harness for wire calls to `catalog` (section 2.2, point 4):
  - move `foreign_searcher_caller`, `anon_wire_caller` and
    `foreign_wire_route` from `helpers.rs` (`:228` to `:262`) to
    `test_proxies.rs`, so `helpers.rs` shrinks;
  - `foreign_wire_route` gains `"did:key:hForeignShop"` →
    `(did_for_service("catalog"), false)` and `"did:key:hForeignShopAnon"`
    → `(…, true)`;
  - `TestNativeServiceProxy` gains `catalog_wire`, chosen when the route's
    service is `catalog`; `helpers.rs` builds it next to
    `native_directory_wire` (`:1132`);
  - `Harness::wire_invoke` (`:508`) gets a sibling `wire_invoke_as(svc,
    env, caller)` in a new `dual_build_parity/wire.rs`, used by the probe.
  - Update `xtask/oversized-test-files.txt` to the new, lower line count
    of `helpers.rs`.
- `stranger_wire_invoke` ([roym_flow.rs:26](../../../../crates/substrate/tests/common/roym_flow.rs#L26))
  takes the interface as an argument; its callers pass
  `DIRECTORY_INTERFACE`.
- `contract.rs` probe (`:192`): `catalog` moves from the all-refuse list
  to the table branch, which becomes one loop over
  `[(DIRECTORY, directory_api::WIRE_REACHABLE), (CATALOG,
  catalog_api::WIRE_REACHABLE)]`, and runs once with the verified caller
  and once with `anon_wire_caller()` (IN-14).
- `mise run build:roym`.
- At its end: `cargo nextest run --workspace` passes (redirected, AGENTS.md
  "Context Budget"), with the existing tests unchanged except the
  `shop_address` key and the probe.

### 6.7 Step S7 — New service, parity and two-node tests

**Commit:** `test(roym): images, shop.image and the shop call`.

- `method_contract/contract_images.rs` (new), `dual_build_parity/shop.rs`
  (new), `crates/substrate/tests/roym_shop_e2e.rs` (new), and the shape
  files of section 7.1. Each test of section 7.1 is written; none is left
  for later. If `contract_images.rs` would pass 800 lines, the limit-edge
  tests go in `contract_image_limits.rs`.
- **Through the Hub's real route.** `method_contract` and parity call
  `invoke` directly, and the 1 MiB caps live in the router
  ([http.rs:119](../../../../crates/router/src/route_handler/http.rs#L119),
  `:125`). So `roym_shop_e2e.rs` sends the large calls through the node's
  gateway `POST /rpc` with a session, as the Hub does. The shared harness
  has `RoymNode::rpc` for this
  ([roym.rs:522](../../../../crates/substrate/tests/common/roym.rs#L522)).
  Add a sibling `rpc_sized(method, params) -> (usize, usize, Value)` that
  also returns the request and response body lengths (`roym.rs` is 728
  lines, and this adds about 20). Each of the three route tests of
  section 7.1 asserts that both lengths are under 1,048,576. If one
  fails, lower `IMAGE_PART_BYTES` (or `READ_PART_BYTES`) before any later
  code depends on it.
- At its end: `cargo nextest run -p syneroym-roym-web --test
  method_contract images`, `--test dual_build_parity shop`, `cargo nextest
  run -p syneroym-substrate --test roym_shop_e2e`.

### 6.8 Step S8 — The Hub and `roymctl`

**Commits:** first `refactor(roym-web): move the verify box to its own
file` (only the move of `buildVerifyBox`, D-D2-9), then
`feat(roym-web): add images to a listing`.

- The files and changes of D-D2-9, and their tests (section 7.1).
- The engine check of `prepare.ts` (D-D2-9): run it in Chromium, Firefox
  and WebKit, and write the segments of each output in section 7.2 of
  this plan. Add `images/strip.ts` only if an engine needs it. Step S8 is
  not done until this is recorded.
- About 19 new messages in `en.ftl` and `hi.ftl` (section 7.5). No
  existing key changes.
- `roymctl roym address` (D-D2-8); its test (section 7.1).
- At its end: `cd crates/roym_web/ui && npm test`, `cargo nextest run -p
  roymctl`.

### 6.9 Step S9 — Stories and e2e helpers

**Commit:** `test(e2e): Bob adds an image to an offering`.

- `demo/20-roym-setup.sh`: after `${upper}_ADDR`
  ([20-roym-setup.sh:43](../../../../crates/substrate/tests/e2e/demo/20-roym-setup.sh#L43)
  to `:48`), read the shop address from the same `$answer` by its prefix,
  `sed -n 's/^catalog service id (shop address): //p'`. If it is empty,
  print "roymctl roym address printed no catalog service id for $name" and
  `return 1`, as for the conversation id. Then
  `demo_set "${upper}_SHOP_ADDR" "$shop_addr"`. The caption becomes "Read
  $name's conversation and shop addresses".
- `hub-helpers.ts`: `saveProfile(page, name, conversationAddress,
  shopAddress?)` fills the new field when given. `publishListing` gains
  `shopAddress: string = E2E_SHOP_ADDRESS` (a constant,
  `'iroh://e2e-shop'`) and **always** fills
  `.listing-shop-address-input`, as it fills the conversation address
  today. So no Playwright test depends on a profile that an earlier test
  saved, and `npx playwright test -g "<one test>"` works on a clean node.
  Test 9 (`:375`) fills the editor's field itself in the same way.
- **Each story reads the new variables itself.** Each spec file builds
  its own `alice` and `bob` objects from the demo environment, so each
  object gets `shopAddr: need('ALICE_SHOP_ADDR')` (or
  `need('BOB_SHOP_ADDR')`), next to `addr`:
  - story 20: `20-roym-chat.spec.ts:27` and `:28`; then `saveProfile` at
    `:39` and `:50` passes `alice.shopAddr` and `bob.shopAddr`, so the
    story's profiles hold real values;
  - story 40: the first test reads `requireEnv(env, 'ALICE_SHOP_ADDR',
    SCRIPT)` next to its other values
    ([40-roym-languages.spec.ts:22](../../../../crates/substrate/tests/e2e/demo/40-roym-languages.spec.ts#L22))
    for `publishListing` at `:92`; the objects at `:138` and `:140` get
    `shopAddr` for `:165`;
  - story 50: the objects at `:23`, `:25`, `:223`, `:225`, `:317` and
    `:319`, for `publishListing` at `:58`, `:251` and `:347`;
  - story 60: the objects at `:40` and `:43`, for `publishListing` at
    `:67`;
  - story 30 publishes nothing and needs no change.
  Each `publishListing` call in these stories passes the publisher's
  `shopAddr`. Story 70 must, because Alice's node reads Bob's photo from
  that address. A story that runs without story 20's new variable fails
  at `need(...)` with the variable's name, not later.
- `tests/roym-hub.spec.ts:333` (test 5): `saveProfile(...,
  'iroh://alice-e2e-shop')`, and it checks the stored profile. This is the
  only Playwright test of the profile field.
- `demo/70-roym-shop.spec.ts` (new), and an image file
  `crates/substrate/tests/e2e/assets/kurta.jpg` (a picture made by the
  project, at most 60 KB, with an EXIF block that holds a GPS tag, added
  with `exiftool`; the file's origin is one line in
  `crates/substrate/tests/e2e/README.md`):
  1. "Bob's screen: write an offering with a photo" — open Listings, title
     "Cotton kurta", category `clothing`, a price, "Add image" with
     `setInputFiles`, an alt text; the image's thumbnail appears in the
     form.
  2. "Bob's screen: save it, and see the photo in the list" — save; the
     row "Cotton kurta" shows an `img` whose `src` starts with
     `data:image/jpeg`. Then the story reads the stored image back with
     `intent.image-get` through `rpcCall`
     ([hub-helpers.ts:23](../../../../crates/substrate/tests/e2e/hub-helpers.ts#L23)),
     joins the parts, and checks
     that the bytes hold neither `Exif` nor `http://ns.adobe.com/xap`.
     The fixture file has a GPS block, so this check fails if the canvas
     step is removed. Publish it to Bob's directory.
  3. (Q2 (c)) "Alice's screen: find it and see Bob's photo" — open
     Directory, search Bob's directory for "kurta"; the hit shows "Show
     photo" and no `img`; tap it; the hit shows an `img` whose `src`
     starts with `data:image/jpeg`.
  Each step opens the screen it needs first (the D1 review's R12 lesson).
- At its end: `mise run demo` passes; `mise run test:e2e` passes
  (redirected).

### 6.10 Step S10 — Docs, sizes and checks

**Commit:** `docs(roym): images, the shop address and shop.image`.

- Living docs and change docs (section 9).
- The deferred backlog (section 8).
- Sizes in task.md section 1 (section 7.4).
- `mise run verify` in the background, with no `--skip`.

### 6.11 Each new refusal code and its tests

Every code goes in `error.data.code`. Every row has a test in both builds
(`method_contract` runs both) and, where the check is in `roym_core`, a
unit test.

| Code | Where | When | Tests |
| --- | --- | --- | --- |
| `image-type` | `intent.image-put` | the first bytes are not JPEG, PNG or WebP, or the walk cannot read the structure; a thumbnail that is not JPEG; `data.image` is `full` or `thumb` | `image/tests.rs` (each format: wrong start, chunk past the end, no end marker, no size); `contract_images.rs` `image_put_answers_each_refusal_code`, `a_png_thumbnail_is_refused` |
| `image-too-large` | `intent.image-part`, `intent.image-put` | a part over 524,288 bytes (`data.image: "part"`); an image over 2,000,000 bytes or a side over 4,096; a thumbnail over 32,768 bytes or a side over 512 | `image/tests.rs` (`a_side_over_the_limit_is_too_large`); `contract_images.rs` (the same function, one row each) |
| `image-metadata` | `intent.image-put` | a segment or chunk not on the allowed list, or bytes after the end (`data.segment: "trailing"`); `data.segment` names it | `image/tests.rs` (one row per refused name in D-D2-2's table, plus the rules added for trailing bytes, `MPF`, a JFIF thumbnail, `JFXX` and `APP14`); `contract_images.rs`; story 70 uploads a photo with EXIF and succeeds, because the browser removed it, and checks the stored bytes |
| `image-part-unknown` | `intent.image-put` | 0 or more than 4 parts, or a part or thumbnail part with no `image_parts` row, or whose blob is gone | `contract_images.rs`; Hub `upload.test.ts` (one retry) |
| `storage-full` | `intent.image-part`, `intent.image-put` | the blob store answers `quota-exceeded` | `catalog`'s own `image_ops/tests.rs` (no host): `quota_exceeded_answers_storage_full` and `a_missing_blob_answers_image_part_unknown`, unit tests of the pure mapping `blob_error_response(BlobError) -> Response` in `image_ops.rs`. Chosen over a harness provider with a small limit: the parity harness builds its providers in `helpers.rs` ([helpers.rs:916](../../../../crates/roym_web/tests/dual_build_parity/helpers.rs#L916), `:1030`, both `u64::MAX`), which is on the oversized list and must not grow. Both builds call the same mapping, so one unit test covers both |
| `image-unknown` | `intent.set` | a reference whose hash has no row, or whose type, size, width, height or thumbnail differ; `data.hash` | `contract_images.rs` (`intent_set_refuses_an_image_it_did_not_store`, `…_a_reference_that_differs_from_the_stored_image`) |
| `images-too-many` | `intent.set`, `validate` | more than 8 images | `intent/tests/images.rs`; `contract_images.rs` |
| `image-not-found` | `shop.image`, `intent.image-get` | no row, or no collection yet; for `shop.image` also no owner whose `intents` row is an active offering naming the hash | `contract_images.rs` (`shop_image_on_a_node_with_no_images_answers_not_found`: the collection does not exist yet); parity `shop.rs`; `roym_shop_e2e.rs` |
| `shop-address-required` | `intent.set` | an offering with no `shop_address` in the input or the profile | `contract_images.rs` (`an_offering_with_no_shop_address_is_refused`, `the_profile_shop_address_is_copied`) |
| `shop-method-not-allowed` | `directory.shop-call` | a method not in `SHOP_CALL_METHODS`; no call is made | parity `shop.rs` (the proxy's invocation count does not move) |
| `shop-answer-too-large` | `directory.shop-call` | an answer over the method's cap | parity `shop.rs` (a canned target `did:key:hOversizedShop` in `canned_source_response`, [trust_harness.rs:673](../../../../crates/roym_web/tests/dual_build_parity/trust_harness.rs#L673)) |
| `shop-unreachable` | `directory.shop-call` | the call failed; `data.reason` from `map_proxy_error` | parity `shop.rs` (the proxy's existing `timeout` and `unbound` targets, [test_proxies.rs:73](../../../../crates/roym_web/tests/dual_build_parity/test_proxies.rs#L73)) |

Checks with no code (a message only, by the record rule): `ImageRefShape`
(bad hash, bad size, long alt, duplicate hash),
`ConversationAddressTooLong`, `PersonError::ShopAddress`, a part that is
not base64url, a `shop.image` hash that is not 64 hex, an offset past the
end. Each has one unit or contract row (section 7.1).

## 7. Tests

### 7.1 New tests, by criterion

- **SH-1, SH-2 (the node's checks).** `image/tests.rs`:
  `each_format_reads_its_width_and_height` (the three real files),
  `a_jpeg_with_app1_exif_is_refused`, `a_jpeg_with_app1_xmp_is_refused`,
  `a_jpeg_with_a_comment_is_refused`, `a_segment_after_a_scan_is_checked`,
  `a_png_with_each_text_chunk_is_refused` (`tEXt`, `zTXt`, `iTXt`, `eXIf`,
  `tIME`), `a_webp_with_exif_or_xmp_is_refused`,
  `an_animated_webp_is_refused`, `a_chunk_past_the_end_is_not_an_image`,
  `a_side_over_the_limit_is_too_large`, `the_thumbnail_side_limit_is_512`,
  `svg_and_gif_are_not_images`, `a_jpeg_with_bytes_after_eoi_is_refused`,
  `a_png_with_bytes_after_iend_is_refused`,
  `a_jpeg_with_an_mpf_segment_is_refused`,
  `a_jfif_with_an_embedded_thumbnail_is_refused`,
  `a_jfxx_segment_is_refused`, `an_app14_that_is_not_adobe_is_refused`,
  `a_long_app14_is_refused`, `an_icc_profile_is_accepted` (JPEG `APP2`,
  PNG `iCCP`, WebP `ICCP`).
- **Limits at their edge** (each with its "just inside" and "just
  outside" case; `>` against `>=` is the usual bug here). Core
  `image/tests.rs`: side 4,096 and 4,097; thumbnail side 512 and 513.
  `intent/tests/images.rs`: 8 and 9 images; alt 512 and 513 bytes;
  `conversation_address` 256 and 257 bytes (`intent/tests.rs`);
  `shop_address` 256 and 257 bytes in the profile (`person.rs`; the record's
  257 case exists since D1b). `contract_images.rs` (both builds): upload
  part 524,288 and 524,289 bytes; image 2,000,000 and 2,000,001 bytes;
  thumbnail 32,768 and 32,769 bytes; a `shop.image` read at
  `offset == bytes` (empty, `done`) and at `offset == bytes + 1`
  (`invalid_params`); a read part of exactly 262,144 bytes and a last part
  of 1 byte.
- **SH-1 (the record).** `intent/tests/images.rs`:
  `nine_images_are_too_many`, `a_want_cannot_hold_images`
  (`field-not-for-kind`, field `images`), `an_image_ref_with_a_short_hash_is_refused`,
  `a_duplicate_image_is_refused`, `a_long_alt_text_is_refused`,
  `alt_text_needs_a_language`, `an_image_with_no_alt_needs_no_language`,
  `an_offering_with_no_images_signs_the_same_bytes` (the JSON has no
  `images` key). `person.rs`: `a_long_shop_address_is_refused`,
  `an_empty_shop_address_is_refused`. `intent/tests.rs`:
  `a_long_conversation_address_is_refused`.
- **SH-18.** `contract_images.rs` (both builds):
  `an_image_round_trips_in_parts` (3 parts up, `image-get` 3 parts down,
  same bytes, hash equals), `image_put_answers_each_refusal_code`,
  `a_one_part_image_survives_the_part_delete`,
  `the_same_image_uploaded_twice_keeps_its_owners`,
  `intent_set_refuses_an_image_it_did_not_store`,
  `intent_set_refuses_a_reference_that_differs_from_the_stored_image`,
  `a_draft_image_is_read_by_the_owner`,
  `an_image_that_is_its_own_thumbnail_is_stored_once`,
  `a_thumbnail_uploaded_later_as_an_image_keeps_both_roles`,
  `a_second_thumbnail_for_a_stored_image_keeps_the_first`,
  `a_missing_part_blob_answers_image_part_unknown`,
  `a_png_thumbnail_is_refused` (the thumbnail-type rule, Q4).
  `catalog`'s own `image_ops/tests.rs` (no host):
  `quota_exceeded_answers_storage_full`,
  `a_missing_blob_answers_image_part_unknown` (section 6.11).
- **IN-15 (who is served).** `contract_images.rs` with
  `wire_invoke_as` (both builds): `an_active_offering_image_is_served`,
  `a_draft_image_is_not_served`, `a_withdrawn_offering_image_is_not_served`,
  `a_thumbnail_is_served_with_its_image`,
  `an_image_removed_from_the_last_offering_is_deleted` (then
  `image-get` → `image-not-found`), `an_image_two_offerings_share_stays_until_both_drop_it`,
  `a_removed_image_is_not_served_while_another_offering_keeps_it` (served
  for the other offering only while that one is active),
  `a_restore_over_an_active_offering_stops_serving_its_image` (save the
  offering withdrawn and export; make it active again, so its image is
  served; import the bundle; `shop.image` → `image-not-found`),
  `a_restore_that_drops_an_image_stops_serving_it`,
  `shop_image_ignores_unknown_input_fields`,
  `shop_image_never_reads_past_the_stored_size`,
  `shop_image_on_a_node_with_no_images_answers_not_found` (the
  `intent_images` collection does not exist yet).
  `a_restore_whose_row_status_differs_from_its_record_is_refused` (a
  bundle row that says `active` over a withdrawn envelope; the import
  answers `invalid_params` and writes nothing).
  `catalog`'s own `shop_ops/tests.rs` (no host): `owner_serves` is false
  for a draft, a withdrawn offering, a want, and an active offering whose
  `image_hashes` does not hold the hash, and true only for an active
  offering that holds it. This is the check that makes a stale owner entry
  (a failed update) harmless: `a_stale_owner_entry_is_never_served`.
  Also `a_row_written_before_images_parses_with_no_hashes` (a row JSON
  with no `image_hashes` key gives a `ServeView` that serves nothing) and
  `serve_view_ignores_the_other_row_fields`.
- **IN-14.** `contract.rs`: the probe, verified and anonymous (step S6).
  `roym_shop_e2e.rs`: `a_stranger_reaches_only_shop_image` (every
  `catalog` method over real QUIC, with `stranger_wire_invoke`).
- **SH-3, SH-17.** Parity `shop.rs` (both builds, numbered after the last
  scenario, 297): 298 an image read through `directory.shop-call` at
  `hForeignShop` equals the stored bytes; 299 the same from an anonymous
  wire caller (`hForeignShopAnon`); 300 `shop-method-not-allowed` makes no
  call; 301 `shop-answer-too-large`; 302 `shop-unreachable` with
  `data.reason` `timed-out` and `not-found`; 303 a remote refusal
  (`image-not-found`) comes back unchanged. `roym_shop_e2e.rs`:
  `node_b_reads_node_a_image_through_its_own_node` (joins the parts and
  checks the SHA-256 in the test), `a_changed_byte_fails_the_hash_check`
  (the test changes one byte of the joined answer and the check fails;
  this is the client rule, and the Hub test below is the same rule in the
  browser).
- **SH-18, the Hub's route** (`roym_shop_e2e.rs`, through `rpc_sized`,
  step S7): `a_full_part_goes_through_the_hub_route` (one
  524,288-byte `intent.image-part`),
  `a_two_megabyte_image_round_trips_in_four_parts` (the largest image, 4
  upload parts, joined, then read back with `intent.image-get` in 8 read
  parts), and `a_full_read_part_of_another_node_fits_the_hub_route` (node
  B reads node A's image through `directory.shop-call`). Each asserts
  that the request and the response body are under 1,048,576 bytes.
- **IN-16.** Parity `shop.rs`: 304 `profile.set` with `shop_address`, then
  `intent.set` with none copies it; 305 `profile.set` with no
  `shop_address` keeps the stored one. `contract_images.rs`:
  `an_offering_with_no_shop_address_is_refused` and
  `the_profile_shop_address_is_copied` (section 6.11).
- **Hub (vitest).** `images/read.test.ts`:
  `shows_an_image_whose_hash_matches`,
  `shows_nothing_when_one_byte_changed`, `joins_parts_until_done`,
  `stops_past_the_expected_bytes`, `stops_when_an_answer_names_another_hash`,
  `stops_on_an_empty_part_that_is_not_done`, `stops_after_the_call_limit`,
  `stops_when_an_answer_offset_is_wrong`,
  `stops_when_a_part_is_over_256_kib`,
  `stops_when_the_answer_claims_more_bytes_than_the_record`,
  `a_thumbnail_needs_one_call`, `read_ignores_the_answers_media_type`
  (the answer says `text/html`; the URL starts with `data:image/jpeg`).
  `images/upload.test.ts`: `splits_into_parts_of_512_kib`,
  `sends_each_part_then_put`, `uploads_images_one_after_the_other`,
  `retries_once_when_a_part_is_unknown` (and gives up after the second
  `image-part-unknown`). `images/codec.test.ts`: base64url round
  trip, hex. `listings/images_section.test.ts`: `allows_at_most_eight`,
  `remove_drops_the_reference`, `alt_text_goes_into_the_reference`.
  `listings/editor.test.ts`: `sends_images_and_shop_address`.
  `screens/profile.test.ts`: `sends_the_shop_address`.
  `screens/listings.test.ts`: `a_row_shows_its_first_image`,
  `a_missing_image_shows_image_missing`, `the_active_note_is_shown`.
  `listings/shop_fields.test.ts`: `the_shop_address_goes_into_the_form`.
  `screens/directory.test.ts` (Q2 (c)):
  `a_hit_makes_no_call_before_the_tap`,
  `a_tap_shows_the_image_when_the_hash_matches`,
  `a_tap_shows_photo_not_available_when_the_hash_differs`,
  `a_second_tap_on_the_same_photo_makes_no_call`.
- **`roymctl`.** The printing moves into a pure function
  `address_lines(conversation_id, catalog_id, hub_host) -> String`, with a
  test that both ids are printed, each on a line that starts with its
  fixed prefix (`conversation service id: ` and
  `catalog service id (shop address): `), because the demo script reads
  them by prefix.
- **Shapes.** `method_shapes/intent_image_part.json`,
  `intent_image_put.json`, `intent_image_get.json`, `shop_image.json`,
  `directory_shop_call_image.json`, `profile_get_with_shop_address.json`;
  `intent_set_new.json`, `intent_get_found.json` and
  `intent_list_with_rows.json` change (`images`, `thumb_hash`).
- **Story 70** (step S9), and story 20's profile step.

### 7.2 Runs and proofs

- After every step: `cargo clippy -q --workspace --all-targets
  --all-features` (from S6) and the step's targeted run, redirected to a
  file (AGENTS.md, "Context Budget").
- `mise run build:roym` before every parity run.
- **Agree as listed is unchanged.** The golden terms file is unchanged:
  `git diff main -- crates/roym_core/src/as_listed/tests/golden_terms.json`
  prints nothing.
- **No other method opened.** The probe test passes with the table, and
  `git grep -n 'WIRE_REACHABLE' -- crates/roym_catalog/src` shows one
  entry.
- **Story 70 shows the image.** `mise run demo` passes, and its step 2
  checks a `data:image/jpeg` source and that the stored bytes hold no
  `Exif` and no XMP marker.
- **The Hub's route holds a full part.** The three route tests of
  section 7.1 (SH-18) pass, so a request and an answer stay under 1 MiB.
- **Each browser engine's JPEG passes the node's walk.** Step S8 fills
  this table:

  | Engine | Segments in `prepare.ts` output | Passes D-D2-2 | Filter needed |
  | --- | --- | --- | --- |
  | Chromium 1223 | `APP0` JFIF with a zero thumbnail, `APP2` `ICC_PROFILE`, `DQT` ×2, `SOF0`, `DHT` ×4, `SOS` | yes | no |
  | Firefox | not run: Playwright's Firefox cannot start in the build environment (macOS denies its `plugin-container` sandbox extension) | not checked | the filter is generic; see the note below |
  | WebKit 2287 | after the filter: `APP0` JFIF with a zero thumbnail, `SOF0`, `DHT` ×4, `DQT` ×2, `DRI`, `SOS`. Before it: also `APP1` `Exif` and `APP13` `Photoshop 3.0` | yes | yes: both are dropped by `images/strip.ts` |

  `prepare.ts` runs `strip.ts` on every output, so the filter is not limited to
  the two engines that were run: it drops every `APPn` that is not one of the
  three the node allows, and every `COM`. The two recorded outputs are kept as
  fixtures and a `roym_core` test runs the node's own walk over them
  (`each_browser_engines_output_passes_the_walk`).

### 7.3 Size risks (files)

- `intent_ops.rs` (556 lines): gains about 20 lines (two calls, the
  profile read, the row field). The image code is in new files.
- `intent.rs` (707 lines): gains about 15 lines (the field, two error
  variants and their codes). `validate_images` is in `intent/images.rs`.
  If `intent.rs` would pass 780, move `IntentError::code` and its sibling
  methods to `intent/error.rs`.
- `client_sources.rs` (330): one visibility change only.
- `merge.rs`, `verify.rs`: a few lines each (Q2 (c)).
- `dual_build_parity/helpers.rs` (1,248, oversized list): it must not
  grow. Step S6 moves about 35 lines out before adding 3, and lowers its
  line in `xtask/oversized-test-files.txt` to the new count (ratchet).
- `dual_build_parity/profile.rs` (1,112, oversized): no change; the
  profile rows go in `shop.rs`.
- `contract.rs` (694): the probe change is about +10 lines; new tests go
  in `contract_images.rs`.
- Hub: `screens/listings.ts` (793) would gain about 27 lines if the new
  parts lived there (the shop address field about 12, the note 3, the
  first image in `listingRow` with "Image missing" 8, the mount 4), so 820.
  So the first commit of step S8 moves `buildVerifyBox` (`:745` to the
  end, about 45 lines) to `listings/verify_box.ts`, and the shop address
  field and the note live in `listings/shop_fields.ts`. `listings.ts`
  then gains about 12 lines net of the move, and ends near 760.
- `roym.rs` in the substrate test harness (728): `rpc_sized` adds about
  20 lines.
- `backup.rs` (153): the owner step is a call to a helper in
  `image_ops/owners.rs`.

### 7.4 Component size

The M08B rule (task.md section 1). Release `wasm32-wasip2`, one `target/`
folder, before (D1b's merge on `main`) and after.

| Component | Before (D1b after) | Limit | Why |
| --- | --- | --- | --- |
| `catalog` | 1,084,691 | +15% (about 162,700) | new record code (images, the scan, owners) |
| `directory` | 1,560,798 | +15% (about 234,100) | calls the record code; the shop call |
| `profile` | 783,638 | +15% (about 117,500) | the profile record gains a field |
| `transaction` | 2,937,258 | +15% | links `IntentPayload`, now with images |
| `conversation` | 1,069,028 | +40 KB | no new record code |
| `scheduling` | 716,776 | +40 KB | no new record code |
| `web` | 311,324 | +40 KB | no new record code |

Expected: `catalog` +40 to +70 KB (the scan, four methods, the row
types); `directory` +10 to +20 KB. The Hub main script may grow by at most
5 KB (`gzip -9`); D2 adds about 400 lines, so measure early (after S8) and
stop and tell the owner if it passes. The Hindi catalog may grow by at
most 1 KB.

### 7.5 Hindi text

New messages, each in `en.ftl` and `hi.ftl`. The owner reviews the Hindi
before the merge. About 19: `directory-hit-show-photo` and
`directory-hit-photo-unavailable` (Q2 (c)), the error line for
`storage-full`, `listing-images-heading`,
`listing-image-add`, `listing-image-remove`, `listing-image-alt`,
`listing-image-too-many`, `listing-image-unreadable`,
`listing-image-missing`, `listing-image-uploading`,
`listing-label-shop-address`, `listing-active-visible-note`,
`profile-shop-address`, `listing-shop-address-required`, and the error
lines for `image-type`, `image-too-large`, `image-metadata`,
`image-unknown`. The exact ids are fixed when the code is written;
`i18n/catalog.test.ts` checks both files.

### 7.6 How D2 avoids the kinds of findings in earlier reviews

- **A demo step that does not open its screen** (D1 R12): each step of
  story 70 opens its screen first (step S9).
- **Planned tests not written** (D1 R13): step S7 writes every test of
  section 7.1, and the exit criteria name each file.
- **A test name that says another thing than the test** (D1 R23): the test
  names of section 7.1 say what each checks; the implementer keeps them.
- **Struct literals and fixtures missed** (D1 P1, P2): section 2.2 points
  12 and 13 count them, and steps S2 to S6 own each group.
- **Check order changed with no deviation** (D1 R14): `validate_images`
  runs after `validate_offering_fields`, so every refusal of D1b keeps its
  place.
- **History text in change docs edited** (D1 R16): step S10 adds rows and
  never edits earlier rows.
- **A blank line that splits a table** (D1 R18, R22): checked in the
  close-out of status.md, the backlog and this plan.
- **Stale citations** (D1 A0, B0): step S0 checks every line again.
- **Oversized files that grow** (the ratchet): section 7.3.

## 8. Deferred backlog

- **Resolve** "`conversation_address` has no length limit" (§11): D2 adds
  the 256-byte limit. Move to "Recently resolved".
- **New** (Q5 (a)): "Images are not in the `catalog` backup bundle" (§4,
  target TBD): after a restore, an offering names images the node does not
  hold, and the Hub shows "image missing".
- **New:** "A failed image owner update can hide an image until the
  offering is saved again" (§12, target TBD): if `add_owners` fails, the
  save fails and nothing changes; if the hint update fails, `shop.image`
  may answer `image-not-found` for an active offering's image until the
  next save (D-D2-5). It never serves an image it should not.
- **Extend** "Three read-modify-write sequences … are unfenced" (§12): it
  already names the `owners` list; add the shared-hash delete of a part
  (D-D2-4).
- **Extend** "An abandoned image upload stays in `catalog`'s blob store"
  (§4): link this plan's D-D2-4 rule for deletes, so the later sweep keeps
  it, and add the stale owner entry that a failed `remove_owners` leaves
  (D-D2-5). The sweep drops an entry whose `intents` row does not name
  the hash.
- **Extend** "The `shop.*` methods on `catalog` have no per-caller rate
  limit" (§12): with Q6 (a), one `shop.image` call reads at most 256 KiB,
  but it decrypts `offset + 256 KiB` (the blob store decrypts from byte
  0), and it reads up to 8 `intents` rows. A full read of a 2 MB image is
  8 calls and about 9 MB decrypted, and repeated calls for the last part
  cost a 2 MB decrypt each. Replace the row's "up to 512 KiB … a full
  image is 4 calls" with these numbers.
- No new `TODO` marker is added.

## 9. Living docs and the change docs at close-out

- **Shop change:** the Test cells of SH-1 (offerings), SH-2, SH-3, SH-17
  (`shop.image`) and SH-18; tick the D2 task; the deviations of section 2.3.
  `status` stays `draft` until D5.
- **Intents change:** the Test cells of IN-14, IN-15 (`shop.image`) and
  IN-16; tick the D2 task; the deviations of section 2.3.
- **Intent-matching change:** the text of "Why not `catalog`"
  ([change.md:128](../../changes/roym-intent-matching/change.md#L128)), as
  the intents doc's "Differences" table asks "at D2": `catalog` is already
  `public`, and since D2 it answers one read-only method off the node
  through an admit table, with no mailbox.
- `docs/system-architecture.md`, "Catalog Search" (`:921`): the `catalog`
  admit table, images in the owner's blob store, and `shop_address`.
- `docs/developer-guide.md`: the new methods, the new codes (in the codes
  table near `:1905`), the part size, and that `roymctl roym address`
  prints the shop address.
- `docs/TERMINOLOGY.md`: shop address, image reference, thumbnail.
- `docs/roym-integrated-experience-spec.md`: an offering's images; "active
  means anyone who has the shop address can see it"; and the privacy rule
  of Q2 (c): "a search result loads a photo from the seller's node only
  when you tap Show photo; that node then learns that your node looked".
- `docs/demo/demo.md`: `roymctl roym address` prints two ids (`:1239`);
  story 70.
- `docs/planning/traceability-matrix.md`: no row names images today;
  change it only if a row names the `catalog` admit gate.
- The demo close-out: the shop doc's `demo:` already lists story 70.

## 10. Exit criteria

- [x] The probe result and the owner's answers to Q1 to Q6 are recorded
      (this plan, section 2.1, and the change docs' deviations;
      2026-12-01).
- [x] Each code of section 6.11 has its tests, and they pass in both
      builds.
- [x] Every test named in section 7.1 exists and passes:
      `image/tests.rs`, `intent/tests/images.rs`,
      `method_contract/contract_images.rs`, `dual_build_parity/shop.rs`
      (298 to 305), `roym_shop_e2e.rs`, and the Hub tests.
- [x] The probe test reads both admit tables, from a verified and an
      anonymous caller, and a stranger reaches only `shop.image` over real
      QUIC.
- [x] A one-part image survives the delete of its part; a shared image
      stays until both offerings drop it; an image that is its own
      thumbnail is stored once.
- [x] `shop.image` checks the `intents` row on every call: a restore that
      withdraws an offering, or drops an image, stops the image being
      served, and `owner_serves` refuses a stale owner entry.
- [x] The three route tests pass: a full upload part, a 2 MB image in
      parts, and a cross-node read part each stay under 1 MiB on the
      Hub's route.
- [x] Every limit has its edge test, inside and outside.
- [x] The engine table of section 7.2 is filled: Chromium and WebKit are
      recorded, and both pass the node's walk (WebKit because of
      `strip.ts`). Playwright's Firefox cannot start in the build
      environment; the filter is generic, and the deviation row says so.
- [x] The golden terms file is unchanged.
- [x] Story 70 passes in `mise run demo`, and stories 20 to 60 still pass
      (13 demo tests).
- [x] Each `SCHEMA_VERSION` of section 3.2 is bumped with its comment:
      `catalog` 8, `profile` 4.
- [ ] Sizes (components, Hub script, Hindi catalog) recorded in task.md
      section 1 and within limits; the owner reviewed the Hindi.
- [x] `xtask/oversized-test-files.txt` has the new, lower count of
      `helpers.rs`.
- [x] Test cells, deviations, living docs and backlog rows of sections 8
      and 9 are done.
- [x] `mise run verify` passes with no `--skip` (CI runs the same gates, and
      it is green at `aebdaa76`).

## 11. What D2 does not do

- Decode or re-encode an image on the node (Q1 (a)).
- Storefront images, links, `shop.resolve` (D3b); `shop.browse`, the
  directory's stored thumbnail and browse results (D4); the offering page
  and the shop page (D5).
- Attribute values and variants (D3a).
- Put images in the backup bundle (Q5 (a)).
- Sweep abandoned parts or images (backlog row).
- Limit how often one caller calls `shop.image` (backlog row).
- Video, or a web page for a visitor with no node.
- Let a service learn its own routing id. The person pastes it.
