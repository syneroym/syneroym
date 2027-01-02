# ADR 0033: EEP transfer and reissue

Reader: developers building Roym's obligation service, and the project owner.

## Status
Accepted

## Related
- ADR-0023 (durable async primitives, supervisor schedules and long tasks)
- ADR-0031 (node-local wake of a service)
- [roym-obligations change document](../planning/changes/roym-obligations/change.md), M08H

## Context
An EEP is an earnest effort promise signed by its issuer (I). Its holder (A) may want to pass it to another person (B). Until this change only I could change who holds an EEP: a redemption or a split went to I and I signed the next version.

A transfer needs two things that did not exist before. A must be able to sign an endorsement to B with no word from I, and I must be able to reissue the same EEP to B on a request signed by B, not by the old holder. Both actions happen when one party may be offline or a stranger to I, so no wire handler may sign in I's name while it answers a request. The code must also stop an honest holder from signing two endorsements that form a double-spend proof, and must survive a crash or a second drive at the same time without signing two versions or two refusals.

## Decision
1. **Endorsement and reissue records.** Three new signed record types at version 1: `eep-endorsement`, `eep-reissue-request` and `eep-reissue-refusal`. The `eep` record and the demand and split request records change in place at version 1. Every new version carries `home_exchange`, copied unchanged along a chain. The chain rule checks the holder, expiry and cause of each next version, including a partial transfer that closes the old version and signs two parts.
2. **Only the drive signs for I.** The wire method `obligation.reissue` verifies and stores facts; `obligation.drive` later signs the next version or a refusal in the owner's name. A pending reissue is stored in `pendreissue:`, a refusal of a version in `refusal:` and a refusal of one endorsement in `answer:`. The signed refusal is kept in its own row `refsig:` made by `create`, and the signed answer in `done:` made by `create` together with the version. Only one of a reissue and an ending can win.
3. **A's lock uses two rows.** `lock:<id>:<v>:<n>` holds the agreement, commitment and facts. `lockuse:<id>:<v>:<n>` holds the signed endorsement, or "freed", made by `create`. Two `endorse` calls at the same time give one record. A second endorsement names every earlier refusal held in `lockanswer:` rows.
4. **One open answer per request, new key per send.** The drive sends an answer or a stored refusal under a key that includes the request id, the send time in seconds, the address number and the chunk number. A request's `reply_to` is address 0 and the endorsement's `reply_to` is address 1 when it differs; equal addresses write one set of rows. The send row uses the same parts. An answer is sent again at most once an hour for one endorsement and address.
5. **Double spend is proof, not blame.** `eep.double-spend-proof` checks a pure rule over two endorsements, their refusals and an optional version that used one. Countersigns from another person's request, a mailbox's stored time or I's version keep an endorsement valid after a key is marked compromised. A's own request is not a countersign.
6. **Recovery and limits.** After a restore, I records a fork for a demand, a split request or an acknowledgement, and answers a demand or split with a signed `version-unknown` decline and a reissue request with a `version-unknown` refusal. A holder that lost its rows asks I for the live versions it held, one open request per issuer, at most one an hour, 64 versions at a time. I signs at most 5 reissues a day for one EEP; a part starts with the parent's count.

## Consequences
- An honest A cannot sign two live endorsements of one version through the normal path.
- I signs at most one next version and one refusal per version, in every order and after a stop at each write.
- A wire call stores facts and never signs for the owner.
- A holder whose node restored an old backup learns from I before it passes the EEP again.
- **What each record shows.** An endorsement shows the old holder, the new holder, the version and the agreement to its two parties and to the issuer. A reissue request shows the same version and endorsement to the issuer. A refusal of a version shows the issuer's winning endorsement and the version that answered it to each loser; the winner is not told. A published double-spend proof shows the winner's endorsement to every reader of the exchange, including the winner who did nothing wrong. Every EEP version shows the home exchange of its issuing deal. A holder with no deal with the issuer may publish a refusal as evidence (H3).
- Two known limits remain: a lock can last 30 days when the writer is silent, and the daily reissue limit can cost days without a mailbox. Both are backlog rows.

## Alternatives considered
- **Store the endorsement in the lock row.** Rejected: two runs could each sign a different endorsement. A unique `lockuse:` row makes one record win.
- **Store the signed refusal in the fact row.** Rejected: two runs could sign two refusals. A separate `refsig:` row made by `create` prevents it.
- **Key answers by request id and send number.** Rejected: a refusal of a version has no answer row to hold a number. The send time and address number keep keys unique without a number.
- **Let the wire handler sign the reissue.** Rejected: a guest must not sign in the owner's name while it answers a verified stranger.
- **Ask I on every reissue after a restore.** Rejected: a fork check and a catch-up path answer from the records I holds; a signed refusal gives a declined holder proof.
