// What exchanges list about one person, a part for each exchange, with their
// opinions apart. No text and no number covers more than one of them.

import { errText, text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import {
  disputedFirstBox,
  lowFirstBox,
  nothingShown,
  opinionsPart,
  recordsPart,
  type Shown,
  statusPart,
  totalsLine,
} from "./evidence_list";
import {
  changed,
  type ListState,
  loadFirst,
  newList,
  rowsOf,
} from "./evidence_pages";
import { button } from "./form_parts";
import {
  addShown,
  boxRead,
  directRead,
  forgetDirectReads,
  type FriendBox,
  friendBoxEl,
  friendBoxes,
} from "./friend_boxes";
import {
  type ClosedGroup,
  closedGroup,
  type CounterpartySet,
  MAX_REVIEWERS,
  type ReadOfExchange,
  reviewersOf,
} from "./reader_labels";

/// The most exchanges that one view reads.
const MAX_EXCHANGES = 4;
/// Fewer reviewers than this can never give the closed-group label.
const MIN_REVIEWERS = 5;

interface Source {
  list: ListState;
  /// Whether the exchange was asked who its reviewers trade with.
  asked: boolean;
  group?: ClosedGroup;
  groupFailed: boolean;
}

/// What was read of each person, by exchange, kept while the page is open so
/// that a redraw reads nothing again.
const kept = new Map<string, Map<string, Source>>();

/// A view that opens after this reads the exchanges again.
export function forgetPublished(subject: string): void {
  kept.delete(subject);
  forgetDirectReads(subject);
}

function sourceOf(subject: string, exchange: string): Source {
  let ofSubject = kept.get(subject);
  if (!ofSubject) kept.set(subject, (ofSubject = new Map()));
  let source = ofSubject.get(exchange);
  if (!source) {
    source = { list: newList(exchange, subject, true), asked: false, groupFailed: false };
    ofSubject.set(exchange, source);
  }
  return source;
}

/// The exchange where the reader found the person, then the reader's own, each
/// once.
async function exchangesToRead(foundAt?: string): Promise<string[]> {
  const out = await call<{ sources?: Array<{ did: string }> }>("exchange.sources");
  const all = [foundAt ?? "", ...(out.sources ?? []).map((source) => source.did)];
  return [...new Set(all)].filter((did) => did !== "").slice(0, MAX_EXCHANGES);
}

const reviewers = (source: Source) =>
  reviewersOf(
    source.list.subject,
    rowsOf(source.list.records).map((row) => row.item),
    rowsOf(source.list.opinions).map((row) => row.item),
  );

/// Asks who the reviewers of an exchange trade with, once. After a failure
/// only the person asks again.
async function askGroup(source: Source): Promise<void> {
  const dids = reviewers(source).slice(0, MAX_REVIEWERS);
  if (source.asked || source.groupFailed || dids.length < MIN_REVIEWERS) return;
  source.asked = true;
  const { exchange, subject } = source.list;
  try {
    const params = { exchange, dids };
    const out = await call<{ sets: CounterpartySet[] }>("exchange.read-counterparty-sets", params);
    source.group = closedGroup(subject, dids, out.sets);
  } catch {
    source.asked = false;
    source.groupFailed = true;
  }
  changed(source.list);
}

/// One exchange after another, so that each is drawn when it arrives. A view
/// that left the page reads no more, because each exchange learns who is looked
/// up.
async function loadAll(sources: Source[], left: () => boolean, redraw: () => void): Promise<void> {
  for (const source of sources) {
    if (left()) return;
    const { list } = source;
    list.open = true;
    if (list.records.pages.length === 0 && !list.error) await loadFirst(list);
    redraw();
  }
}

function readOf({ list }: Source): ReadOfExchange {
  const unread = list.records.pages.length === 0 && !list.error;
  return {
    state: list.loading || unread ? "reading" : list.error ? "failed" : "read",
    records: rowsOf(list.records).map((row) => row.item),
    opinions: rowsOf(list.opinions).map((row) => row.item),
  };
}

const heading = (source: Source) => {
  const name = exchangeName(source.list.exchange);
  return text("h5", t("view-published-at", { name }), "view-source-name");
};

function groupLine(source: Source): HTMLElement[] {
  if (source.groupFailed) {
    const retry = button(t("messages-retry-button"), "view-closed-group-retry", () => {
      source.groupFailed = false;
      changed(source.list);
    });
    return [text("p", t("view-closed-group-failed"), "view-closed-group"), retry];
  }
  if (!source.group) return [];
  const counts = { inside: String(source.group.inside), counted: String(source.group.counted) };
  return [text("p", t("view-closed-group", counts), "view-closed-group")];
}

function recordsSection(source: Source, earlier: Set<string>): HTMLElement {
  const { list } = source;
  const section = document.createElement("section");
  section.className = "view-source";
  section.appendChild(heading(source));
  const totals = totalsLine(list.totals);
  if (totals) section.appendChild(totals);
  if (list.records.pages.length > 0) {
    const count = String(reviewers(source).length);
    section.append(
      text("p", t("view-publishers", { count }), "view-publishers"),
      ...groupLine(source),
      disputedFirstBox(list),
    );
  }
  section.append(...recordsPart(list, earlier), ...statusPart(list));
  return section;
}

function opinionsSection(source: Source, earlier: Set<string>): HTMLElement[] {
  const cards = opinionsPart(source.list, earlier);
  if (cards.length === 0) return [];
  const section = document.createElement("section");
  section.className = "view-source-opinions";
  section.appendChild(heading(source));
  const low = lowFirstBox(source.list);
  if (low) section.appendChild(low);
  section.append(...cards);
  return [section];
}

export interface PublishedHosts {
  /// The column of records.
  records: HTMLElement;
  /// Where the opinions go, below the columns.
  opinions: HTMLElement;
}

/// What one view has read: the exchanges, and the boxes for their friends.
function readsOf(sources: Source[]): ReadOfExchange[] {
  const subject = sources[0]?.list.subject ?? "";
  const boxes = friendBoxes(sources.map((source) => source.list));
  return [...sources.map(readOf), ...boxes.map((box) => boxRead(subject, box))];
}

/// The records of each exchange with the boxes of its friends under them.
/// `shown` takes what each one shows, in the order of the page.
function recordColumn(sources: Source[], shown: Shown, redraw: () => void): HTMLElement[] {
  const boxes = friendBoxes(sources.map((source) => source.list));
  return sources.map((source) => {
    const section = recordsSection(source, shown.records);
    addShown(shown, { ...readOf(source), opinions: [] });
    const { subject, exchange } = source.list;
    const under = boxes.filter((box: FriendBox) => box.under === exchange);
    for (const box of under) {
      section.appendChild(friendBoxEl(box, { subject, earlier: shown, redraw }));
      addShown(shown, boxRead(subject, box));
    }
    return section;
  });
}

function draw(hosts: PublishedHosts, sources: Source[], redraw: () => void): void {
  const note = text("p", t("view-lookup-note"), "view-lookup-note");
  const shown = nothingShown();
  hosts.records.replaceChildren(note, ...recordColumn(sources, shown, redraw));
  if (sources.length === 0) {
    hosts.records.replaceChildren(text("p", t("view-no-exchange"), "view-no-exchange"));
  }
  const opinions = sources.flatMap((source) => {
    const section = opinionsSection(source, shown.opinions);
    addShown(shown, { ...readOf(source), records: [] });
    return section;
  });
  const title =
    opinions.length > 0 ? [text("h4", t("view-opinions-heading"), "view-opinions-heading")] : [];
  hosts.opinions.replaceChildren(...title, ...opinions);
}

/// The lists whose changes draw a view again, the direct reads of friends too.
function listsOf(sources: Source[]): ListState[] {
  const boxes = friendBoxes(sources.map((source) => source.list));
  const direct = boxes.map((box) => directRead(sources[0].list.subject, box.part.source));
  return [...sources.map((source) => source.list), ...direct];
}

/// Draws the column of the exchanges and their opinions, and reads each one
/// that was not read yet. `onRead` hears what each one has given so far.
export function renderPublishedPart(
  hosts: PublishedHosts,
  subject: string,
  foundAt: string | undefined,
  onRead: (reads: ReadOfExchange[]) => void,
): void {
  const left = () => !hosts.records.isConnected;
  const start = async () => {
    const exchanges = await exchangesToRead(foundAt);
    const sources = exchanges.map((exchange) => sourceOf(subject, exchange));
    const redraw = () => {
      if (left()) return listsOf(sources).forEach((list) => list.watchers.delete(redraw));
      draw(hosts, sources, redraw);
      onRead(readsOf(sources));
      for (const source of sources) if (!source.list.loading) void askGroup(source);
    };
    for (const { list } of sources) list.watchers.add(redraw);
    redraw();
    await loadAll(sources, left, redraw);
  };
  start().catch((err: unknown) => {
    const retry = button(t("messages-retry-button"), "view-sources-retry", () =>
      renderPublishedPart(hosts, subject, foundAt, onRead),
    );
    hosts.records.replaceChildren(text("p", errText(err), "error-text"), retry);
    onRead([{ state: "failed", records: [], opinions: [] }]);
  });
}
