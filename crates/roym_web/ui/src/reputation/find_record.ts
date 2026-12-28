// Finds the record of one deal among what an exchange holds about a person. The
// exchange has no search by deal, so the pages are read and checked until the
// record of the deal turns up.

import { call } from "../rpc";
import type { ReadEvidenceItem, ReadEvidenceOutput } from "./types";

/// The most pages one search reads before the person asks to look further, and
/// the most records of one page that are checked by id.
export const MAX_SEARCH_PAGES = 5;
const MAX_CHECKED_IDS = 20;

export interface SearchInput {
  exchange: string;
  subject: string;
  publisher: string;
  agreement: string;
  /// The ids of this node's own record of the deal. A record that the owner of
  /// the exchange removed has no content, so only its id ties it to the deal.
  ownIds?: string[];
  cursor?: string;
  /// The earlier result of the same search, when the person looks further.
  removedAt?: number;
}

export type Search =
  | { state: "found"; item: ReadEvidenceItem }
  | { state: "removed"; atSecs: number }
  /// `cursor` says that more pages can be read. `removedAt` says that the owner
  /// removed records of the publisher, which cannot be tied to a deal.
  | { state: "not-found"; cursor?: string; removedAt?: number };

function readPage(input: SearchInput, cursor: string | undefined, ids: string[]) {
  return call<ReadEvidenceOutput>("exchange.read-evidence", {
    exchange: input.exchange,
    subject_did: input.subject,
    record_ids: ids,
    ...(cursor ? { cursor } : {}),
  });
}

/// Reads the picked records until the deal's is among them, or a call checks
/// nothing new. One call checks a bounded number of signatures.
async function checkPicked(
  input: SearchInput,
  cursor: string | undefined,
  picked: string[],
): Promise<ReadEvidenceItem | undefined> {
  let ids = picked;
  while (ids.length > 0) {
    const wanted = new Set(ids);
    const page = await readPage(input, cursor, ids);
    const items = page.records.filter((item) => wanted.has(item.record_id));
    const found = items.find((item) => item.record?.view.deal.agreement === input.agreement);
    if (found) return found;
    const pending = items
      .filter((item) => item.state === "not-checked" && item.removed_at_secs === undefined)
      .map((item) => item.record_id);
    if (pending.length >= ids.length) return undefined;
    ids = pending;
  }
  return undefined;
}

export async function findRecord(input: SearchInput): Promise<Search> {
  const own = new Set(input.ownIds ?? []);
  let cursor = input.cursor;
  let removedAt = input.removedAt;
  for (let page = 0; page < MAX_SEARCH_PAGES; page += 1) {
    const listed = await readPage(input, cursor, []);
    // The publisher and the ids of an unchecked page are only the exchange's
    // word, so they choose what to check and are never shown as a result.
    const theirs = listed.records.filter((item) => item.publisher_did === input.publisher);
    for (const item of listed.records) {
      if (item.removed_at_secs === undefined) continue;
      if (own.has(item.record_id)) return { state: "removed", atSecs: item.removed_at_secs };
      if (own.size === 0 && item.publisher_did === input.publisher) {
        removedAt = item.removed_at_secs;
      }
    }
    const picked = theirs
      .filter((item) => item.removed_at_secs === undefined)
      .slice(0, MAX_CHECKED_IDS)
      .map((item) => item.record_id);
    const found = await checkPicked(input, cursor, picked);
    if (found) return { state: "found", item: found };
    if (!listed.next_cursor) return { state: "not-found", removedAt };
    cursor = listed.next_cursor;
  }
  return { state: "not-found", cursor, removedAt };
}
