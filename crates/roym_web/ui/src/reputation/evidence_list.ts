// Every record and published opinion that one exchange holds about a person,
// page by page. The totals are the exchange's own count. Each one is drawn as
// checked only after this node checked it.

import { checkbox, text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { button } from "./form_parts";
import { opinionCard } from "./opinion_card";
import { readErrorWords } from "./outcome_words";
import { recordCard } from "./record_card";
import type {
  EvidenceTotals,
  OpinionTotals,
  ReadEvidenceItem,
  ReadEvidenceOutput,
  ReadOpinionItem,
} from "./types";

interface Page<T> {
  /// Where the page starts. Absent for the first one.
  cursor?: string;
  items: T[];
}

/// One of the two lists of an exchange's answer. Each has its own cursor.
interface Paged<T> {
  pages: Page<T>[];
  next?: string;
}

export interface ListState {
  exchange: string;
  subject: string;
  open: boolean;
  records: Paged<ReadEvidenceItem>;
  opinions: Paged<ReadOpinionItem>;
  totals?: EvidenceTotals;
  opinionTotals?: OpinionTotals;
  disputedFirst: boolean;
  lowFirst: boolean;
  loading: boolean;
  error?: string;
  /// Where the list is drawn now. A redraw of the thread makes a new one.
  host?: HTMLElement;
}

export function newList(exchange: string, subject: string): ListState {
  return {
    exchange,
    subject,
    open: false,
    records: { pages: [] },
    opinions: { pages: [] },
    disputedFirst: false,
    lowFirst: false,
    loading: false,
  };
}

/// Which page of which list to read. With neither cursor, the first page of
/// both comes back.
interface Asked {
  cursor?: string;
  opinionsCursor?: string;
  ids?: string[];
}

function read(list: ListState, asked: Asked) {
  return call<ReadEvidenceOutput>("exchange.read-evidence", {
    exchange: list.exchange,
    subject_did: list.subject,
    ...(asked.cursor ? { cursor: asked.cursor } : {}),
    ...(asked.opinionsCursor ? { opinions_cursor: asked.opinionsCursor } : {}),
    ...(asked.ids ? { record_ids: asked.ids } : {}),
  });
}

/// Runs one read and draws the list again, whether it worked or not.
async function reading(list: ListState, work: () => Promise<void>): Promise<void> {
  if (list.loading) return;
  list.loading = true;
  list.error = undefined;
  draw(list);
  try {
    await work();
  } catch (err) {
    list.error = readErrorWords(err);
  }
  list.loading = false;
  draw(list);
}

function addRecords(list: ListState, cursor: string | undefined, out: ReadEvidenceOutput) {
  list.records.pages.push({ cursor, items: out.records });
  list.records.next = out.next_cursor;
  list.totals = out.totals;
}

function addOpinions(list: ListState, cursor: string | undefined, out: ReadEvidenceOutput) {
  list.opinions.pages.push({ cursor, items: out.opinions ?? [] });
  list.opinions.next = out.next_opinions_cursor;
  list.opinionTotals = out.opinion_totals ?? list.opinionTotals;
}

function loadFirst(list: ListState): Promise<void> {
  return reading(list, async () => {
    const out = await read(list, {});
    addRecords(list, undefined, out);
    addOpinions(list, undefined, out);
  });
}

function loadMoreRecords(list: ListState): Promise<void> {
  return reading(list, async () => {
    const cursor = list.records.next;
    addRecords(list, cursor, await read(list, { cursor }));
  });
}

function loadMoreOpinions(list: ListState): Promise<void> {
  return reading(list, async () => {
    const cursor = list.opinions.next;
    addOpinions(list, cursor, await read(list, { opinionsCursor: cursor }));
  });
}

/// Reads one item again, from the page that holds it, and puts it in its place.
function loadOne<T extends { record_id: string }>(
  list: ListState,
  page: Page<T>,
  id: string,
  asked: Asked,
  from: (out: ReadEvidenceOutput) => T[],
): Promise<void> {
  return reading(list, async () => {
    const out = await read(list, { ...asked, ids: [id] });
    const fresh = from(out).find((item) => item.record_id === id);
    if (!fresh) return;
    page.items = page.items.map((item) => (item.record_id === id ? fresh : item));
  });
}

/// The items that the exchange listed again: the same deal by the same person,
/// after one that was checked. An exchange can list one twice, each time with a
/// good signature.
function repeated<T extends { code?: string }>(
  items: T[],
  keyOf: (item: T) => string | undefined,
): Set<T> {
  const seen = new Set<string>();
  const again = new Set<T>();
  for (const item of items) {
    if (item.code === "repeated-record") {
      again.add(item);
      continue;
    }
    const key = keyOf(item);
    if (key === undefined) continue;
    if (seen.has(key)) again.add(item);
    else seen.add(key);
  }
  return again;
}

function recordKey(item: ReadEvidenceItem): string | undefined {
  const agreement = item.record?.view.deal.agreement;
  return agreement === undefined ? undefined : `${agreement}\n${item.publisher_did}`;
}

function opinionKey(item: ReadOpinionItem): string | undefined {
  const agreement = item.opinion?.view.deal.agreement;
  return agreement === undefined ? undefined : `${agreement}\n${item.author_did}`;
}

function disputed(item: ReadEvidenceItem): number {
  return item.record && item.record.not_received.length > 0 ? 0 : 1;
}

function rating(item: ReadOpinionItem): number {
  return item.opinion?.rating ?? 3;
}

function recordEl(list: ListState, page: Page<ReadEvidenceItem>, item: ReadEvidenceItem) {
  const asked = { cursor: page.cursor };
  const onRead = () => void loadOne(list, page, item.record_id, asked, (out) => out.records);
  return recordCard(item, { source: exchangeName(list.exchange), onRead });
}

function opinionEl(list: ListState, page: Page<ReadOpinionItem>, item: ReadOpinionItem) {
  const asked = { opinionsCursor: page.cursor };
  const from = (out: ReadEvidenceOutput) => out.opinions ?? [];
  return opinionCard(item, {
    title: t("evidence-list-opinion-by", { name: shortAddress(item.author_did) }),
    source: exchangeName(list.exchange),
    onRead: () => void loadOne(list, page, item.record_id, asked, from),
  });
}

/// The count of a list and its items, each drawn once.
function itemsOf<T>(
  rows: Array<{ page: Page<T>; item: T }>,
  again: Set<T>,
  twice: string,
  el: (page: Page<T>, item: T) => HTMLElement,
): HTMLElement[] {
  const shown = rows.filter((row) => !again.has(row.item)).length;
  const count = text("p", t("evidence-list-shown", { count: String(shown) }), "evidence-list-shown");
  const drawn = rows.map(({ page, item }) => {
    if (!again.has(item)) return el(page, item);
    return text("p", twice, "evidence-list-twice");
  });
  return [count, ...drawn];
}

function rowsOf<T>(list: Paged<T>): Array<{ page: Page<T>; item: T }> {
  return list.pages.flatMap((page) => page.items.map((item) => ({ page, item })));
}

function recordsOf(list: ListState): HTMLElement[] {
  const rows = rowsOf(list.records);
  const again = repeated(rows.map((row) => row.item), recordKey);
  if (list.disputedFirst) rows.sort((a, b) => disputed(a.item) - disputed(b.item));
  return itemsOf(rows, again, t("evidence-list-twice"), (page, item) => recordEl(list, page, item));
}

function opinionTotalsLine(totals: OpinionTotals): string {
  return t("opinion-list-totals", {
    opinions: String(totals.opinions),
    good: String(totals.rated_2),
    fair: String(totals.rated_1),
    bad: String(totals.rated_0),
    unrated: String(totals.unrated),
    withdrawn: String(totals.withdrawn),
  });
}

/// The published opinions, when the exchange has any. They have their own count
/// and their own cursor.
function opinionsOf(list: ListState): HTMLElement[] {
  const rows = rowsOf(list.opinions);
  if (rows.length === 0) return [];
  const again = repeated(rows.map((row) => row.item), opinionKey);
  if (list.lowFirst) rows.sort((a, b) => rating(a.item) - rating(b.item));
  const out = [text("h5", t("opinion-list-heading"), "opinion-list-heading")];
  if (list.opinionTotals) {
    out.push(text("p", opinionTotalsLine(list.opinionTotals), "opinion-list-totals"));
  }
  const twice = t("opinion-list-twice");
  out.push(...itemsOf(rows, again, twice, (page, item) => opinionEl(list, page, item)));
  if (list.opinions.next && !list.loading) {
    const more = button(t("opinion-list-more"), "opinion-list-more", () => {
      void loadMoreOpinions(list);
    });
    out.push(more);
  }
  return out;
}

function sortBox(list: ListState): HTMLElement {
  const box = document.createElement("div");
  box.className = "evidence-list-sort";
  const sort = checkbox(t("evidence-list-disputed-first"), list.disputedFirst);
  sort.box.onchange = () => {
    list.disputedFirst = sort.box.checked;
    draw(list);
  };
  box.appendChild(sort.wrap);
  if (list.opinions.pages.some((page) => page.items.length > 0)) {
    const low = checkbox(t("opinion-list-low-first"), list.lowFirst);
    low.wrap.classList.add("opinion-list-low-first");
    low.box.onchange = () => {
      list.lowFirst = low.box.checked;
      draw(list);
    };
    box.appendChild(low.wrap);
  }
  box.appendChild(text("p", t("evidence-list-sort-loaded"), "evidence-list-sort-note"));
  return box;
}

function draw(list: ListState): void {
  const host = list.host;
  if (!host) return;
  host.replaceChildren();
  if (!list.open) return;
  if (list.totals) {
    const line = t("evidence-list-totals", {
      records: String(list.totals.records),
      withdrawn: String(list.totals.withdrawn),
      disputed: String(list.totals.with_not_received),
    });
    host.appendChild(text("p", line, "evidence-list-totals"));
  }
  const read = list.records.pages.length > 0;
  if (read) host.append(sortBox(list), ...recordsOf(list));
  if (read && list.records.next && !list.loading) {
    const more = button(t("evidence-list-more"), "evidence-list-more", () => {
      void loadMoreRecords(list);
    });
    host.appendChild(more);
  }
  host.append(...opinionsOf(list));
  if (list.error) host.appendChild(text("p", list.error, "error-text evidence-list-error"));
  if (list.loading) {
    host.appendChild(text("p", t("outcome-reading"), "evidence-list-reading"));
  } else if (!read) {
    const retry = button(t("messages-retry-button"), "evidence-list-retry", () => {
      void loadFirst(list);
    });
    host.appendChild(retry);
  }
}

export function renderList(host: HTMLElement, list: ListState): void {
  list.host = host;
  draw(list);
}

export function openList(list: ListState): void {
  list.open = true;
  if (list.records.pages.length === 0 && !list.loading && !list.error) void loadFirst(list);
  else draw(list);
}
