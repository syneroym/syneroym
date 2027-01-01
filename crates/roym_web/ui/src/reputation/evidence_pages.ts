// The pages of what one exchange lists about one person: its records and its
// published opinions, each with its own cursor. Nothing here draws.

import { call } from "../rpc";
import { readErrorWords } from "./outcome_words";
import type {
  EvidenceTotals,
  OpinionTotals,
  ReadEvidenceItem,
  ReadEvidenceOutput,
  ReadEvidencePart,
  ReadOpinionItem,
} from "./types";

export interface Page<T> {
  /// Where the page starts. Absent for the first one.
  cursor?: string;
  items: T[];
}

/// One of the two lists of an exchange's answer. Each has its own cursor.
export interface Paged<T> {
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
  /// Whether the first page also asks the friends of the exchange.
  askFriends: boolean;
  parts: ReadEvidencePart[];
  loading: boolean;
  /// The read that is running, when there is one.
  pending?: Promise<void>;
  error?: string;
  /// Draw the list again in each place where it stands now.
  watchers: Set<() => void>;
}

export function newList(exchange: string, subject: string, askFriends = false): ListState {
  return {
    exchange,
    subject,
    open: false,
    records: { pages: [] },
    opinions: { pages: [] },
    disputedFirst: false,
    lowFirst: false,
    askFriends,
    parts: [],
    loading: false,
    watchers: new Set(),
  };
}

export function changed(list: ListState): void {
  for (const draw of [...list.watchers]) draw();
}

/// Which page of which list to read. With neither cursor, the first page of
/// both comes back.
interface Asked {
  cursor?: string;
  opinionsCursor?: string;
  ids?: string[];
  /// 1 asks the friends too. The node takes it for a first page only.
  hops?: 1;
}

function read(list: ListState, asked: Asked) {
  return call<ReadEvidenceOutput>("exchange.read-evidence", {
    exchange: list.exchange,
    subject_did: list.subject,
    ...(asked.cursor ? { cursor: asked.cursor } : {}),
    ...(asked.opinionsCursor ? { opinions_cursor: asked.opinionsCursor } : {}),
    ...(asked.ids ? { record_ids: asked.ids } : {}),
    ...(asked.hops ? { hops: asked.hops } : {}),
  });
}

async function run(list: ListState, work: () => Promise<void>): Promise<void> {
  try {
    await work();
  } catch (err) {
    list.error = readErrorWords(err);
  }
  list.loading = false;
  changed(list);
}

/// Runs one read and draws the list again, whether it worked or not. While a
/// read runs, another one only waits for it.
function reading(list: ListState, work: () => Promise<void>): Promise<void> {
  if (list.loading) return list.pending ?? Promise.resolve();
  list.loading = true;
  list.error = undefined;
  changed(list);
  list.pending = run(list, work);
  return list.pending;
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

export function loadFirst(list: ListState): Promise<void> {
  return reading(list, async () => {
    const out = await read(list, list.askFriends ? { hops: 1 } : {});
    addRecords(list, undefined, out);
    addOpinions(list, undefined, out);
    list.parts = out.parts ?? [];
  });
}

export function loadMoreRecords(list: ListState): Promise<void> {
  return reading(list, async () => {
    const cursor = list.records.next;
    addRecords(list, cursor, await read(list, { cursor }));
  });
}

export function loadMoreOpinions(list: ListState): Promise<void> {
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

export function loadRecord(list: ListState, page: Page<ReadEvidenceItem>, id: string) {
  return loadOne(list, page, id, { cursor: page.cursor }, (out) => out.records);
}

export function loadOpinion(list: ListState, page: Page<ReadOpinionItem>, id: string) {
  const asked = { opinionsCursor: page.cursor };
  return loadOne(list, page, id, asked, (out) => out.opinions ?? []);
}

export function rowsOf<T>(list: Paged<T>): Array<{ page: Page<T>; item: T }> {
  return list.pages.flatMap((page) => page.items.map((item) => ({ page, item })));
}

/// A record is one deal as one person published it.
export function recordKey(item: ReadEvidenceItem): string | undefined {
  const agreement = item.record?.view.deal.agreement;
  return agreement === undefined ? undefined : `${agreement}\n${item.publisher_did}`;
}

/// An opinion is one deal as one person wrote about it.
export function opinionKey(item: ReadOpinionItem): string | undefined {
  const agreement = item.opinion?.view.deal.agreement;
  return agreement === undefined ? undefined : `${agreement}\n${item.author_did}`;
}
