import { describe, expect, it } from "vitest";
import type { MembershipLabel } from "../exchanges/membership";
import { AUTHOR, BUYER, DAY, dealView, evidenceItem, uncheckedItem } from "../testing/evidence";
import { opinionItem, uncheckedOpinion } from "../testing/opinion";
import {
  closedGroup,
  type CounterpartySet,
  distinctCounterparties,
  manyInOneDay,
  type ReadOfContacts,
  type ReadOfExchange,
  reviewersOf,
  trustWarning,
} from "./reader_labels";
import type { ReadEvidenceItem, ReadOpinionItem } from "./types";

const SUBJECT = "did:key:zSubject";
const SELF = "did:key:zSelf";

const reviewer = (n: number) => `did:key:zReviewer${n}`;
const reviewers = (count: number) => Array.from({ length: count }, (_, n) => reviewer(n + 1));

/// What the exchange lists for reviewers who each trade with the subject and
/// with two others: inside the group for the first `inside`, outside for the
/// rest.
function sets(count: number, inside: number): CounterpartySet[] {
  return reviewers(count).map((did, n) => {
    const others =
      n < inside
        ? [reviewer(((n + 1) % count) + 1), reviewer(((n + 2) % count) + 1)]
        : [`did:key:zOutside${n}a`, `did:key:zOutside${n}b`];
    return { did, counterparties: [SUBJECT, ...others] };
  });
}

const group = (count: number, inside: number) =>
  closedGroup(SUBJECT, reviewers(count), sets(count, inside));

describe("the closed-group label", () => {
  it("does not show for five first-time customers", () => {
    const first = reviewers(5).map((did) => ({ did, counterparties: [SUBJECT] }));
    expect(closedGroup(SUBJECT, reviewers(5), first)).toBeUndefined();
  });

  it.each([
    [5, 4, { inside: 4, counted: 5 }],
    [10, 7, { inside: 7, counted: 10 }],
    [10, 6, undefined],
    [4, 4, undefined],
  ])("of %s counted reviewers with %s inside", (count, inside, label) => {
    expect(group(count, inside)).toEqual(label);
  });

  it("does not take exactly half of the others as inside", () => {
    const half = reviewers(5).map((did, n) => ({
      did,
      counterparties: [reviewer(((n + 1) % 5) + 1), `did:key:zOutside${n}`],
    }));
    expect(closedGroup(SUBJECT, reviewers(5), half)).toBeUndefined();
  });

  it("leaves the subject and the reviewer out of every count", () => {
    // Each has one counterparty besides the two that count for nothing.
    const one = reviewers(5).map((did, n) => ({
      did,
      counterparties: [SUBJECT, did, reviewer(((n + 1) % 5) + 1)],
    }));
    expect(closedGroup(SUBJECT, reviewers(5), one)).toBeUndefined();
    const withSubject = [SUBJECT, ...reviewers(5)];
    expect(closedGroup(SUBJECT, withSubject, sets(5, 5))).toEqual({ inside: 5, counted: 5 });
    // Three more who traded with the subject and with one other person are not
    // counted, so they do not thin out the group.
    const once = [6, 7, 8].map((n) => ({
      did: reviewer(n),
      counterparties: [SUBJECT, `did:key:zOnly${n}`],
    }));
    expect(closedGroup(SUBJECT, reviewers(8), [...sets(5, 5), ...once])).toEqual({
      inside: 5,
      counted: 5,
    });
  });

  it("counts a cut set with the names that it got", () => {
    const cut = sets(5, 5).map((set) => ({ ...set, total: 400, truncated: true }));
    expect(closedGroup(SUBJECT, reviewers(5), cut)).toEqual({ inside: 5, counted: 5 });
  });
});

const VALID = { kind: "verdict", state: "valid" } as MembershipLabel;
const NONE: MembershipLabel = { kind: "no-credential" };

function record(publisher: string, membership?: MembershipLabel): ReadEvidenceItem {
  return { ...evidenceItem(), publisher_did: publisher, membership: membership ?? NONE };
}

function opinion(author: string): ReadOpinionItem {
  return { ...opinionItem(), author_did: author, membership: NONE };
}

const contacts = (more: Partial<ReadOfContacts> = {}): ReadOfContacts => ({
  state: "read",
  answers: 0,
  unreadable: false,
  ...more,
});

const exchange = (more: Partial<ReadOfExchange> = {}): ReadOfExchange => ({
  state: "read",
  records: [],
  opinions: [],
  ...more,
});

const warning = (from: ReadOfContacts, at: ReadOfExchange[]) => trustWarning(SELF, from, at);

describe("the warning that nobody whom the reader trusts stands behind it", () => {
  it("shows when nothing was read that the reader trusts", () => {
    expect(warning(contacts(), [exchange({ records: [record(reviewer(1))] })])).toBe("nobody");
    expect(warning(contacts(), [])).toBe("nobody");
  });

  it("is stopped by one answer of a contact", () => {
    expect(warning(contacts({ answers: 1 }), [exchange({ state: "failed" })])).toBe("none");
  });

  it("is stopped by a publisher with a credential that holds", () => {
    const at = exchange({ records: [record(reviewer(1), VALID)] });
    expect(warning(contacts({ state: "reading" }), [at])).toBe("none");
  });

  it.each([
    ["record", exchange({ records: [record(SELF)] })],
    ["opinion", exchange({ opinions: [opinion(SELF)] })],
  ])("is stopped by the reader's own checked %s", (_, at) => {
    expect(warning(contacts(), [at])).toBe("none");
  });

  it("is not stopped by a record that was not checked, even the reader's own", () => {
    const records = [{ ...uncheckedItem(), publisher_did: SELF }];
    const opinions = [{ ...uncheckedOpinion(), author_did: SELF }];
    expect(warning(contacts(), [exchange({ records, opinions })])).toBe("nobody");
  });

  it("waits for every read to end", () => {
    expect(warning(contacts(), [exchange(), exchange({ state: "reading" })])).toBe("waiting");
    expect(warning(contacts({ state: "reading" }), [exchange()])).toBe("waiting");
  });

  it.each([
    ["a failed read of an exchange", contacts(), [exchange({ state: "failed" })]],
    ["a failed read of the contacts", contacts({ state: "failed" }), [exchange()]],
    ["an answer that cannot be shown", contacts({ unreadable: true }), [exchange()]],
    [
      "a label that is unknown",
      contacts(),
      [exchange({ records: [{ ...record(reviewer(1)), membership: undefined }] })],
    ],
  ])("says that it could not be checked after %s", (_, from, at) => {
    expect(warning(from, at)).toBe("incomplete");
  });
});

describe("the counts of one source", () => {
  it("counts a publisher of a record and an opinion once, and not the subject", () => {
    const records = [record(reviewer(1)), record(SUBJECT), uncheckedItem()];
    const opinions = [opinion(reviewer(1)), opinion(reviewer(2))];
    expect(reviewersOf(SUBJECT, records, opinions)).toEqual([reviewer(1), reviewer(2)]);
  });

  it("counts two deals with one person once", () => {
    const views = [dealView(), dealView()];
    views[1].deal.agreement = "agreement-2";
    expect(distinctCounterparties(AUTHOR, views)).toBe(1);
    expect(distinctCounterparties(BUYER, views)).toBe(1);
  });
});

/// A deal between the fixture's two parties, formed at `secs`.
function formedAt(n: number, secs: number) {
  const view = dealView();
  view.deal.agreement = `agreement-${n}`;
  for (const receipt of view.records) receipt.issued_at_secs = secs;
  return view;
}

const inADay = (count: number) => Array.from({ length: count }, (_, n) => formedAt(n, DAY + n));

describe("many deals with one person in one day", () => {
  it.each([
    [5, false],
    [6, true],
  ])("of %s deals shows: %s", (count, shown) => {
    expect(manyInOneDay(AUTHOR, inADay(count))).toBe(shown);
  });

  it("counts a deal that appears twice once", () => {
    expect(manyInOneDay(AUTHOR, [...inADay(5), ...inADay(5)])).toBe(false);
  });

  it("does not add the deals of two days", () => {
    const views = [...inADay(5), formedAt(6, DAY + 86_400)];
    expect(manyInOneDay(AUTHOR, views)).toBe(false);
  });
});
