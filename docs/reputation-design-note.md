# Design note: reputation in Syneroym

*Reader: developers.*

Reputation helps a person decide whom to trust, with no central authority that
decides it. This note says which principles hold, what is built, and which ideas
are still open.

The living docs describe what Roym does. This note does not repeat them and does
not add requirements. Everything under [Open ideas](#open-ideas) is an idea: it
is not built, and it is not a plan unless the
[deferred backlog](planning/deferred-backlog.md) or the
[roadmap](planning/roadmap.md) says so.

In a deal, the **quote author** is the party that wrote the quote, and the
**counterparty** is the party that accepted it. Each can write about the other.

## Principles

1. **Evidence, not a score.** Roym gives a reader signed records and says where
   each one came from. It computes no score over them, and it does not use them
   to rank search results. We can evaluate
   [reputation in search ranking](#reputation-in-search-ranking) later.
2. **Every claim has a signature that the reader can check.** A signature shows
   who said something. It does not show that it is true.
3. **A person chooses what they show.** Showing less is allowed. It is then less
   evidence, and the reader is told that the person chose it.
4. **A missing record says nothing.** A reader must not read it as good or as
   bad.
5. **Hidden fields stay hidden.** Amounts, payment details, places and texts of a
   deal are not shown to a third person
   ([ADR-0032](decisions/0032-disclosure-of-deal-evidence.md)).
6. **The other side can answer.** A response stays beside the record that it
   answers.
7. **Signatures do not stop fake identities.** One person can make many
   identities and deals between them. Roym answers this with contacts that the
   reader added by hand, counts of different counterparties, and labels. A label
   is never a penalty.
8. **Judgment belongs to the reader.** Different people and communities may read
   the same evidence in different ways.

## What is built

| Part | Where it is described |
| --- | --- |
| Signed receipts of an agreement and of its fulfilment | [`[P2P-REP]` requirements](system-requirements-spec.md#p2p-rep-peer-reputation--trust) |
| Evidence records and sealed opinions at the home exchange of a deal, with responses and withdrawals | [Trust and reputation](system-architecture.md#trust--reputation) |
| Questions to your own contacts about a person, one level | [Developer guide](developer-guide.md#contact-questions) |
| Showing your own deal or a card of numbers in a chat | [Developer guide](developer-guide.md#shown-records) |
| One view of a person with three sources side by side, the reader's labels, and the records of friend exchanges | [What is known about a person](roym-integrated-experience-spec.md#what-is-known-about-a-person) |
| Membership credentials and revocations of a SynOrg | [Trust and reputation](system-architecture.md#trust--reputation) |

The words *shown deal*, *standing card*, *three sources* and *friend part* are
in [TERMINOLOGY.md](TERMINOLOGY.md).

## Open ideas

### Showing that a history is complete

**Idea.** Today a person shows the records that they choose. A reader cannot see
what was left out.

- **Count and sequence numbers.** The person signs how many records they have,
  and each receipt has a sequence number. A gap can then be seen.
- **A commitment over the whole history.** The person builds an append-only
  structure, such as a Merkle tree or a Merkle Mountain Range, over all their
  records and publishes only its root. Later they can show one record with a
  proof that it is part of that history. They cannot change an old record
  without changing the root. Other peers can keep roots, so a step back to an
  older state can be seen.
- **Random audit.** The person first publishes the root and a claim, for example
  "90 000 of 100 000 counterparties were satisfied". The reader then chooses
  random positions, and the person shows those records with their proofs. The
  choice must come after the commitment, so the person cannot prepare the
  sample. The reader compares the share in the sample with the claim.
- **A record that cannot be shown.** An audit can find a record correct, find it
  wrong, or get no record because the law or privacy does not allow it. The
  third result is not proof of bad behaviour. A history with many such records
  can be checked less, so it should count for less.
- **Later.** Zero-knowledge proofs could prove a property of many records without
  showing them.

A sample gives confidence, not proof. A larger sample gives more confidence, and
the reader can choose a larger sample for a larger decision. A few bad deals that
are left out are not found this way. Removed old records reduce what can be
audited later; they do not break the commitment.

### Weighing who says it

**Idea.** Not every statement needs the same weight.

- A counterparty that appears in many places in the reader's own view can count
  less (inverse frequency).
- A reviewer with a long history and many different counterparties can count more
  than a new identity that praises many people.

### Trust through people

**Idea.** A reader can learn from contacts of contacts, not only from direct
contacts.

- A source that is further away counts less, and each contact has a limit.
- A graph method (in the family of PageRank or EigenTrust) can spread trust from
  the people whom one reader trusts. It is computed for that reader, on the
  reader's node. It is not one global score. A simple form:

  ```text
  R_U(P) = sum over i of Trust_U(i) × EdgeQuality(i, P) × Decay(distance)
  ```

- A group of fake identities can praise itself as much as it wants. With such a
  method, its weight depends on how much trust enters the group from outside.
  Making identities is cheap; getting independent trust must not be.
- Simple forms of EigenTrust are known to be weak against fake identities. Later
  work, such as Relative Rank, RAW and personalised hitting time, is the place to
  start.

### Keys for one context

**Idea.** A reviewer signs with a key that is used in one context only, linked to
their main identity by a certificate that only they can reveal. This hides that
two reviews come from one person. It waits until an authority can confirm "one
key for each member for each context".

### Vouching

**Idea.** A person says that they stand behind another person: they know them,
they made a deal with them, or they recommend their work. This helps somebody who
is new and has no deals. It does not move the reputation of one person to the
other. A strong vouch could have a cost for the person who gave it, if it turns
out to be wrong.

### Advisories of a SynOrg

**Idea.** A person sends a set of evidence to a SynOrg, and the SynOrg publishes
a signed advisory. Today a SynOrg can only suspend its own members.

### Showing hidden fields with consent

**Idea.** Both parties sign, when the deal forms, who may see its hidden fields
and until when. See ADR-0032, decision 4. Today a cheap deal and a large deal
look the same to a third person.

### Time

**Idea.** Newer behaviour says more than old behaviour, and a person should be
able to recover from a mistake. Today no record loses weight with time. An
exchange removes a record after the time that its owner set.

### Disputes

**Idea.** Today both statements stay visible: the record and the response to it.
A record of a decision by a trusted third person, such as a community arbiter,
is not built.

### Context

**Idea.** A person can be good at one kind of work and not at another. A deal
already shows one top-level category. A reader could group and filter evidence by
it.

### Reputation in search ranking

**Idea.** Search results could be ordered partly by reputation. Today no result
is. We can evaluate it, but it has downsides:

- **Starvation.** A new person has no deals, so search shows them low. Then they
  get few or no deals, and they cannot build a reputation.
- **Concentration.** People at the top get more deals, so more reputation, so
  they stay at the top.
- **A central judge.** An exchange that ranks by reputation decides whom a
  searcher trusts. This is against principle 8.
- **Fake deals.** A higher position is a reason to make deals between identities
  of one person.
- **Missing records.** A rank puts a person with no records lower. So a missing
  record says something, which is against principle 4.
- **Privacy.** To rank by published records, the reader's node must look up every
  person in the results, and each exchange that is asked can see this. The other
  way is to trust numbers that an exchange sends.

A rank also needs a number from the records. An evaluation must show how it
handles each downside, and how it fits principle 1.

**One way to try it**, which uses no published records:

1. The exchange matches and orders results with no reputation.
2. The reader's node moves up people whom the reader has a good reason to trust:
   their own deals that ended well, and answers that their contacts already gave.
   Nothing new leaves the node.
3. Some places, for example 1 in 5, go to people chosen at random among those
   whom the reader does not know. Each has a label. The choice is by person, not
   by listing, so more listings do not give more chances. The order stays the
   same during one search.

The node can mix only what the exchanges sent. To help a person who never reaches
those results, an exchange must also add some random ones. This needs no
judgment about anyone. The random places help with starvation and concentration,
not with fake deals.

Today **For you** on the reader's node already moves contacts and past
counterparties up, however the deal ended. Steps 2 and 3 can help there too.

**Another way: a claim that the reader can check.** This one uses published
records.

- A person publishes counts, not a rank: for example deals, deals that ended
  well, and different counterparties. With the counts they publish a commitment
  to the full list, as in
  [Showing that a history is complete](#showing-that-a-history-is-complete).
- The exchange passes the claim on. It does not order by it.
- The reader decides, on their own node, whether claims change the order.
  Until it is checked, a claim is only what the person says.
- The reader picks records at random after the commitment, and the person shows
  them. The reader sees the counterparty identities in that sample. The same
  identity many times means few different people. Contacts of the reader count
  for more than strangers.
- If a signed claim contradicts a signed record, the reader has proof that
  others can check. No answer is not proof.

What this does not solve:

- **Left-out deals.** A deal that was never added to the list cannot be picked.
  A person who leaves out every bad deal claims that all deals ended well, and
  every sample agrees.
- **Small lies.** If 10 of 200 listed records are false, a check of 20 records
  finds at least one about 2 times in 3. Many readers who pick on their own find
  it more often.
- **Fake identities.** New identities are cheap, so many different
  counterparties prove nothing alone. A group that mostly deals with itself is a
  warning, not a proof.
- **Privacy.** Each shown record names a counterparty. Many checks show much of
  a person's customer list.
- **A rule changes.** Search results carry no evidence today
  ([ADR-0032](decisions/0032-disclosure-of-deal-evidence.md), decision 7). A
  claim in results needs a new decision.

## What Roym does not do

- One merged score, or a rank of people by reputation. A rank in search results
  can be evaluated later: see
  [Reputation in search ranking](#reputation-in-search-ranking).
- A claim that a person showed all their deals.
- Passing on another person's records as your own answer to a contact.
