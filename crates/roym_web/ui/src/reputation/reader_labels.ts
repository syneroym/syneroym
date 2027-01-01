// The counts and labels of the view of one person. Each one is a rule over what
// the view has read, and none of them calls the node or draws anything.

import type { MembershipLabel } from "../exchanges/membership";
import { formedOn } from "./record_words";
import type {
  CheckState,
  PresentationView,
  ReadEvidenceItem,
  ReadOpinionItem,
} from "./types";

export type ReadState = "reading" | "read" | "failed";

/// What the person's contacts showed about the subject.
export interface ReadOfContacts {
  state: ReadState;
  /// The answers that arrived and can be shown.
  answers: number;
  /// Whether an answer arrived that cannot be shown.
  unreadable: boolean;
}

/// What one exchange listed about the subject.
export interface ReadOfExchange {
  state: ReadState;
  records: ReadEvidenceItem[];
  opinions: ReadOpinionItem[];
}

interface Entry {
  did: string;
  state: CheckState;
  membership?: MembershipLabel;
}

const entriesOf = (records: ReadEvidenceItem[], opinions: ReadOpinionItem[]): Entry[] => [
  ...records.map((r) => ({ did: r.publisher_did, state: r.state, membership: r.membership })),
  ...opinions.map((o) => ({ did: o.author_did, state: o.state, membership: o.membership })),
];

const checkedOf = (records: ReadEvidenceItem[], opinions: ReadOpinionItem[]): Entry[] =>
  entriesOf(records, opinions).filter((entry) => entry.state === "checked");

/// `waiting` until it is known whether there is anything to say.
export type TrustWarning = "waiting" | "none" | "nobody" | "incomplete";

const isValid = (label?: MembershipLabel) => label?.kind === "verdict" && label.state === "valid";

const isUnknown = (label?: MembershipLabel) =>
  label === undefined || (label.kind === "verdict" && label.state === "unknown");

/// Whether nobody whom the reader trusts stands behind anything that was read.
/// A contact who showed a deal or an opinion is trusted, and so is a publisher
/// with a credential that holds. The reader's own record counts too, because
/// the reader knows that deal.
export function trustWarning(
  self: string,
  contacts: ReadOfContacts,
  exchanges: ReadOfExchange[],
): TrustWarning {
  const checked = exchanges.flatMap((e) => checkedOf(e.records, e.opinions));
  if (contacts.answers > 0) return "none";
  if (checked.some((entry) => entry.did === self || isValid(entry.membership))) return "none";
  const parts = [contacts, ...exchanges];
  if (parts.some((part) => part.state === "reading")) return "waiting";
  const incomplete =
    contacts.unreadable ||
    parts.some((part) => part.state === "failed") ||
    checked.some((entry) => isUnknown(entry.membership));
  return incomplete ? "incomplete" : "nobody";
}

/// The people other than `subject` who published a checked record or opinion
/// about them at one exchange, each once and in the order of the lists.
export function reviewersOf(
  subject: string,
  records: ReadEvidenceItem[],
  opinions: ReadOpinionItem[],
): string[] {
  const dids = checkedOf(records, opinions).map((entry) => entry.did);
  return [...new Set(dids)].filter((did) => did !== subject);
}

/// The most reviewers that one question to an exchange names.
export const MAX_REVIEWERS = 20;
const MIN_COUNTED = 5;
const MIN_INSIDE_PERCENT = 70;

export interface CounterpartySet {
  did: string;
  counterparties: string[];
}

export interface ClosedGroup {
  inside: number;
  counted: number;
}

/// Whether most reviewers mostly trade with each other. A reviewer is counted
/// with two or more counterparties besides the subject, so that the first-time
/// customers of a new shop give no label. A counted reviewer is inside when
/// more than half of those counterparties are other counted reviewers.
export function closedGroup(
  subject: string,
  reviewers: string[],
  sets: CounterpartySet[],
): ClosedGroup | undefined {
  const listed = new Map(sets.map((set) => [set.did, set.counterparties]));
  const others = new Map(
    reviewers
      .filter((did) => did !== subject)
      .map((did) => {
        const theirs = (listed.get(did) ?? []).filter((c) => c !== subject && c !== did);
        return [did, [...new Set(theirs)]] as const;
      }),
  );
  const counted = new Set([...others].filter(([, c]) => c.length >= 2).map(([did]) => did));
  const inside = [...counted].filter((did) => {
    const theirs = others.get(did) ?? [];
    return theirs.filter((c) => counted.has(c)).length * 2 > theirs.length;
  }).length;
  const most = inside * 100 >= counted.size * MIN_INSIDE_PERCENT;
  return counted.size >= MIN_COUNTED && most ? { inside, counted: counted.size } : undefined;
}

const otherParty = (subject: string, view: PresentationView) =>
  view.deal.quote_author_did === subject
    ? view.deal.counterparty_did
    : view.deal.quote_author_did;

/// How many people the deals of `views` were made with.
export function distinctCounterparties(subject: string, views: PresentationView[]): number {
  return new Set(views.map((view) => otherParty(subject, view))).size;
}

const DEALS_IN_A_DAY = 5;
const DAY_SECS = 86_400;

/// Whether more than five of the deals were made with one person on one day,
/// by UTC. A deal that stands in two lists counts once.
export function manyInOneDay(subject: string, views: PresentationView[]): boolean {
  const days = new Map<string, Set<string>>();
  for (const view of views) {
    const formed = formedOn(view);
    if (formed === undefined) continue;
    const key = `${otherParty(subject, view)} ${Math.floor(formed / DAY_SECS)}`;
    const deals = days.get(key) ?? new Set<string>();
    days.set(key, deals.add(view.deal.agreement));
  }
  return [...days.values()].some((deals) => deals.size > DEALS_IN_A_DAY);
}
