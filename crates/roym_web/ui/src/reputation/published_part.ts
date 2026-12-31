// What exchanges list about one person, a part for each exchange, with their
// opinions apart. No text and no number covers more than one of them.

import { errText, text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import {
  disputedFirstBox,
  lowFirstBox,
  opinionsPart,
  recordsPart,
  statusPart,
  totalsLine,
} from "./evidence_list";
import {
  changed,
  type ListState,
  loadFirst,
  newList,
  opinionKey,
  recordKey,
  rowsOf,
} from "./evidence_pages";
import { button } from "./form_parts";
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
}

function sourceOf(subject: string, exchange: string): Source {
  let ofSubject = kept.get(subject);
  if (!ofSubject) kept.set(subject, (ofSubject = new Map()));
  let source = ofSubject.get(exchange);
  if (!source) {
    source = { list: newList(exchange, subject), asked: false, groupFailed: false };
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

const keysOf = <T>(items: T[], keyOf: (item: T) => string | undefined) =>
  items.flatMap((item) => keyOf(item) ?? []);

/// The records and the opinions that the sources above this one already show.
function shownAbove(sources: Source[], at: number) {
  const above = sources.slice(0, at).map(readOf);
  return {
    records: new Set(above.flatMap((read) => keysOf(read.records, recordKey))),
    opinions: new Set(above.flatMap((read) => keysOf(read.opinions, opinionKey))),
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
  const totals = totalsLine(list);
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

function draw(hosts: PublishedHosts, sources: Source[]): void {
  const note = text("p", t("view-lookup-note"), "view-lookup-note");
  const above = sources.map((_, at) => shownAbove(sources, at));
  const records = sources.map((source, at) => recordsSection(source, above[at].records));
  hosts.records.replaceChildren(note, ...records);
  if (sources.length === 0) {
    hosts.records.replaceChildren(text("p", t("view-no-exchange"), "view-no-exchange"));
  }
  const opinions = sources.flatMap((source, at) => opinionsSection(source, above[at].opinions));
  const title =
    opinions.length > 0 ? [text("h4", t("view-opinions-heading"), "view-opinions-heading")] : [];
  hosts.opinions.replaceChildren(...title, ...opinions);
}

/// Draws the column of the exchanges and their opinions, and reads each one
/// that was not read yet. `onRead` hears what each one has given so far.
export function renderPublishedPart(
  hosts: PublishedHosts,
  subject: string,
  foundAt: string | undefined,
  onRead: (reads: ReadOfExchange[]) => void,
): void {
  let seen = hosts.records.isConnected;
  const left = () => {
    if (hosts.records.isConnected) seen = true;
    return seen && !hosts.records.isConnected;
  };
  const start = async () => {
    const exchanges = await exchangesToRead(foundAt);
    const sources = exchanges.map((exchange) => sourceOf(subject, exchange));
    const redraw = () => {
      if (left()) return sources.forEach(({ list }) => list.watchers.delete(redraw));
      draw(hosts, sources);
      onRead(sources.map(readOf));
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
