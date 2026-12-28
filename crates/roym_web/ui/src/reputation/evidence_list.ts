// Every record that one exchange holds about a person, page by page. The totals
// are the exchange's own count. A record is drawn as checked only after this
// node checked it.

import { checkbox, text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { button } from "./form_parts";
import { readErrorWords } from "./outcome_words";
import { recordCard } from "./record_card";
import type { EvidenceTotals, ReadEvidenceItem, ReadEvidenceOutput } from "./types";

interface Page {
  cursor?: string;
  items: ReadEvidenceItem[];
}

export interface ListState {
  exchange: string;
  subject: string;
  open: boolean;
  pages: Page[];
  next?: string;
  totals?: EvidenceTotals;
  disputedFirst: boolean;
  loading: boolean;
  error?: string;
  /// Where the list is drawn now. A redraw of the thread makes a new one.
  host?: HTMLElement;
}

export function newList(exchange: string, subject: string): ListState {
  return { exchange, subject, open: false, pages: [], disputedFirst: false, loading: false };
}

function read(list: ListState, cursor: string | undefined, ids?: string[]) {
  return call<ReadEvidenceOutput>("exchange.read-evidence", {
    exchange: list.exchange,
    subject_did: list.subject,
    ...(cursor ? { cursor } : {}),
    ...(ids ? { record_ids: ids } : {}),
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

function loadPage(list: ListState, cursor: string | undefined): Promise<void> {
  return reading(list, async () => {
    const out = await read(list, cursor);
    list.pages.push({ cursor, items: out.records });
    list.next = out.next_cursor;
    list.totals = out.totals;
  });
}

function loadOne(list: ListState, page: Page, id: string): Promise<void> {
  return reading(list, async () => {
    const out = await read(list, page.cursor, [id]);
    const fresh = out.records.find((item) => item.record_id === id);
    if (!fresh) return;
    page.items = page.items.map((item) => (item.record_id === id ? fresh : item));
  });
}

/// The records that the exchange listed again: the same deal by the same
/// publisher, after one that was checked. An exchange can list one twice, each
/// time with a good signature.
function repeated(items: ReadEvidenceItem[]): Set<ReadEvidenceItem> {
  const seen = new Set<string>();
  const again = new Set<ReadEvidenceItem>();
  for (const item of items) {
    if (item.code === "repeated-record") {
      again.add(item);
      continue;
    }
    const agreement = item.record?.view.deal.agreement;
    if (agreement === undefined) continue;
    const key = `${agreement}\n${item.publisher_did}`;
    if (seen.has(key)) again.add(item);
    else seen.add(key);
  }
  return again;
}

function disputed(item: ReadEvidenceItem): number {
  return item.record && item.record.not_received.length > 0 ? 0 : 1;
}

function itemEl(list: ListState, page: Page, item: ReadEvidenceItem): HTMLElement {
  return recordCard(item, {
    source: exchangeName(list.exchange),
    onRead: () => void loadOne(list, page, item.record_id),
  });
}

function itemsOf(list: ListState): HTMLElement[] {
  const rows = list.pages.flatMap((page) => page.items.map((item) => ({ page, item })));
  const again = repeated(rows.map((row) => row.item));
  if (list.disputedFirst) rows.sort((a, b) => disputed(a.item) - disputed(b.item));
  const shown = rows.filter((row) => !again.has(row.item)).length;
  const count = text("p", t("evidence-list-shown", { count: String(shown) }), "evidence-list-shown");
  const drawn = rows.map(({ page, item }) => {
    if (!again.has(item)) return itemEl(list, page, item);
    return text("p", t("evidence-list-twice"), "evidence-list-twice");
  });
  return [count, ...drawn];
}

function sortBox(list: ListState): HTMLElement {
  const box = document.createElement("div");
  box.className = "evidence-list-sort";
  const sort = checkbox(t("evidence-list-disputed-first"), list.disputedFirst);
  sort.box.onchange = () => {
    list.disputedFirst = sort.box.checked;
    draw(list);
  };
  box.append(sort.wrap, text("p", t("evidence-list-sort-loaded"), "evidence-list-sort-note"));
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
  if (list.pages.length > 0) host.append(sortBox(list), ...itemsOf(list));
  if (list.error) host.appendChild(text("p", list.error, "error-text evidence-list-error"));
  if (list.loading) {
    host.appendChild(text("p", t("outcome-reading"), "evidence-list-reading"));
  } else if (list.pages.length === 0) {
    const retry = button(t("messages-retry-button"), "evidence-list-retry", () => {
      void loadPage(list, undefined);
    });
    host.appendChild(retry);
  } else if (list.next) {
    const more = button(t("evidence-list-more"), "evidence-list-more", () => {
      void loadPage(list, list.next);
    });
    host.appendChild(more);
  }
}

export function renderList(host: HTMLElement, list: ListState): void {
  list.host = host;
  draw(list);
}

export function openList(list: ListState): void {
  list.open = true;
  if (list.pages.length === 0 && !list.loading && !list.error) void loadPage(list, undefined);
  else draw(list);
}
