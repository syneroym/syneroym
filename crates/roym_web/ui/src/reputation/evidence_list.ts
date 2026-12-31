// Every record and published opinion that one exchange holds about a person,
// page by page. The totals are the exchange's own count. Each one is drawn as
// checked only after this node checked it.

import { checkbox, text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import {
  changed,
  type ListState,
  loadFirst,
  loadMoreOpinions,
  loadMoreRecords,
  loadOpinion,
  loadRecord,
  opinionKey,
  type Page,
  recordKey,
  rowsOf,
} from "./evidence_pages";
import { button } from "./form_parts";
import { opinionCard } from "./opinion_card";
import { recordCard } from "./record_card";
import type {
  EvidenceTotals,
  OpinionTotals,
  ReadEvidenceItem,
  ReadEvidencePart,
  ReadOpinionItem,
} from "./types";

export { type ListState, newList } from "./evidence_pages";

/// The records and the opinions that the page already shows higher up.
export interface Shown {
  records: Set<string>;
  opinions: Set<string>;
}

export const nothingShown = (): Shown => ({ records: new Set(), opinions: new Set() });

/// The items that are listed again: the same deal by the same person, after one
/// that was checked, here or in a list above (`earlier`). An exchange can list
/// one twice, each time with a good signature.
function repeated<T extends { code?: string }>(
  items: T[],
  keyOf: (item: T) => string | undefined,
  earlier: Set<string>,
): Set<T> {
  const seen = new Set(earlier);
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

function disputed(item: ReadEvidenceItem): number {
  return item.record && item.record.not_received.length > 0 ? 0 : 1;
}

function rating(item: ReadOpinionItem): number {
  return item.opinion?.rating ?? 3;
}

function recordEl(list: ListState, page: Page<ReadEvidenceItem>, item: ReadEvidenceItem) {
  const onRead = () => void loadRecord(list, page, item.record_id);
  return recordCard(item, { source: exchangeName(list.exchange), onRead });
}

function opinionEl(list: ListState, page: Page<ReadOpinionItem>, item: ReadOpinionItem) {
  return opinionCard(item, {
    title: t("evidence-list-opinion-by", { name: shortAddress(item.author_did) }),
    source: exchangeName(list.exchange),
    onRead: () => void loadOpinion(list, page, item.record_id),
  });
}

/// What stands in the place of an item that is listed again.
function twiceWords(key: string | undefined, earlier: Set<string>, twice: string): string {
  return key !== undefined && earlier.has(key) ? t("view-already-shown") : twice;
}

/// The count of a list and its items, each drawn once.
function itemsOf<T>(
  rows: Array<{ page: Page<T>; item: T }>,
  again: Set<T>,
  twice: (item: T) => string,
  el: (page: Page<T>, item: T) => HTMLElement,
): HTMLElement[] {
  const shown = rows.filter((row) => !again.has(row.item)).length;
  const count = text("p", t("evidence-list-shown", { count: String(shown) }), "evidence-list-shown");
  const drawn = rows.map(({ page, item }) => {
    if (!again.has(item)) return el(page, item);
    return text("p", twice(item), "evidence-list-twice");
  });
  return [count, ...drawn];
}

/// The records and opinions of a friend's part. The part is not a list, so
/// none of them is read again on its own.
export function partItems(part: ReadEvidencePart, source: string, earlier: Shown): HTMLElement[] {
  const records = part.records ?? [];
  const opinions = part.opinions ?? [];
  const out: HTMLElement[] = [];
  if (records.length > 0) {
    const again = repeated(records, recordKey, earlier.records);
    const twice = (item: ReadEvidenceItem) =>
      twiceWords(recordKey(item), earlier.records, t("evidence-list-twice"));
    const rows = records.map((item) => ({ page: { items: records }, item }));
    out.push(...itemsOf(rows, again, twice, (_, item) => recordCard(item, { source })));
  }
  if (opinions.length > 0) {
    const again = repeated(opinions, opinionKey, earlier.opinions);
    const twice = (item: ReadOpinionItem) =>
      twiceWords(opinionKey(item), earlier.opinions, t("opinion-list-twice"));
    const rows = opinions.map((item) => ({ page: { items: opinions }, item }));
    out.push(text("h5", t("opinion-list-heading"), "opinion-list-heading"));
    if (part.opinion_totals) {
      out.push(text("p", opinionTotalsLine(part.opinion_totals), "opinion-list-totals"));
    }
    const card = (item: ReadOpinionItem) => {
      const title = t("evidence-list-opinion-by", { name: shortAddress(item.author_did) });
      return opinionCard(item, { title, source });
    };
    out.push(...itemsOf(rows, again, twice, (_, item) => card(item)));
  }
  return out;
}

/// The loaded records, with the button for the next page. `earlier` holds the
/// records that a list above already shows.
export function recordsPart(list: ListState, earlier = new Set<string>()): HTMLElement[] {
  if (list.records.pages.length === 0) return [];
  const rows = rowsOf(list.records);
  const again = repeated(rows.map((row) => row.item), recordKey, earlier);
  if (list.disputedFirst) rows.sort((a, b) => disputed(a.item) - disputed(b.item));
  const twice = (item: ReadEvidenceItem) =>
    twiceWords(recordKey(item), earlier, t("evidence-list-twice"));
  const out = itemsOf(rows, again, twice, (page, item) => recordEl(list, page, item));
  if (list.records.next && !list.loading) {
    const more = button(t("evidence-list-more"), "evidence-list-more", () => {
      void loadMoreRecords(list);
    });
    out.push(more);
  }
  return out;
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
export function opinionsPart(list: ListState, earlier = new Set<string>()): HTMLElement[] {
  const rows = rowsOf(list.opinions);
  if (rows.length === 0) return [];
  const again = repeated(rows.map((row) => row.item), opinionKey, earlier);
  if (list.lowFirst) rows.sort((a, b) => rating(a.item) - rating(b.item));
  const out = [text("h5", t("opinion-list-heading"), "opinion-list-heading")];
  if (list.opinionTotals) {
    out.push(text("p", opinionTotalsLine(list.opinionTotals), "opinion-list-totals"));
  }
  const twice = (item: ReadOpinionItem) =>
    twiceWords(opinionKey(item), earlier, t("opinion-list-twice"));
  out.push(...itemsOf(rows, again, twice, (page, item) => opinionEl(list, page, item)));
  if (list.opinions.next && !list.loading) {
    const more = button(t("opinion-list-more"), "opinion-list-more", () => {
      void loadMoreOpinions(list);
    });
    out.push(more);
  }
  return out;
}

export function disputedFirstBox(list: ListState): HTMLElement {
  const sort = checkbox(t("evidence-list-disputed-first"), list.disputedFirst);
  sort.box.onchange = () => {
    list.disputedFirst = sort.box.checked;
    changed(list);
  };
  return sort.wrap;
}

export function lowFirstBox(list: ListState): HTMLElement | undefined {
  if (!list.opinions.pages.some((page) => page.items.length > 0)) return undefined;
  const low = checkbox(t("opinion-list-low-first"), list.lowFirst);
  low.wrap.classList.add("opinion-list-low-first");
  low.box.onchange = () => {
    list.lowFirst = low.box.checked;
    changed(list);
  };
  return low.wrap;
}

function sortBox(list: ListState): HTMLElement {
  const box = document.createElement("div");
  box.className = "evidence-list-sort";
  box.appendChild(disputedFirstBox(list));
  const low = lowFirstBox(list);
  if (low) box.appendChild(low);
  box.appendChild(text("p", t("evidence-list-sort-loaded"), "evidence-list-sort-note"));
  return box;
}

/// The exchange's own count of what it holds about the person.
export function totalsLine(totals?: EvidenceTotals): HTMLElement | undefined {
  if (!totals) return undefined;
  const line = t("evidence-list-totals", {
    records: String(totals.records),
    withdrawn: String(totals.withdrawn),
    disputed: String(totals.with_not_received),
  });
  return text("p", line, "evidence-list-totals");
}

/// The error of the last read, and that a read runs or can be tried again.
export function statusPart(list: ListState): HTMLElement[] {
  const out: HTMLElement[] = [];
  if (list.error) out.push(text("p", list.error, "error-text evidence-list-error"));
  if (list.loading) {
    out.push(text("p", t("outcome-reading"), "evidence-list-reading"));
  } else if (list.records.pages.length === 0) {
    const retry = button(t("messages-retry-button"), "evidence-list-retry", () => {
      void loadFirst(list);
    });
    out.push(retry);
  }
  return out;
}

/// The whole list of one exchange: its count, its records and opinions, and
/// where the read stands.
export function listParts(list: ListState, earlier: Shown = nothingShown()): HTMLElement[] {
  const totals = totalsLine(list.totals);
  return [
    ...(totals ? [totals] : []),
    ...(list.records.pages.length > 0 ? [sortBox(list)] : []),
    ...recordsPart(list, earlier.records),
    ...opinionsPart(list, earlier.opinions),
    ...statusPart(list),
  ];
}

function draw(list: ListState, host: HTMLElement): void {
  host.replaceChildren(...(list.open ? listParts(list) : []));
}

/// Draws the list in `host`, which is its only place from now on.
export function renderList(host: HTMLElement, list: ListState): void {
  list.watchers.clear();
  list.watchers.add(() => draw(list, host));
  draw(list, host);
}

export function openList(list: ListState): void {
  list.open = true;
  if (list.records.pages.length === 0 && !list.loading && !list.error) void loadFirst(list);
  else changed(list);
}
