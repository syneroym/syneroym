// What the friends of the exchanges listed about one person, a box for each
// friend. Each part was checked against the friend itself, and no count in a
// box is added to another.

import { text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { sourceErrorWords } from "../exchanges/source_errors";
import { t } from "../i18n/i18n";
import {
  listParts,
  openList,
  partItems,
  type Shown,
  statusPart,
  totalsLine,
} from "./evidence_list";
import { type ListState, newList, opinionKey, recordKey, rowsOf } from "./evidence_pages";
import { button } from "./form_parts";
import type { ReadOfExchange } from "./reader_labels";
import type { ReadEvidenceItem, ReadEvidencePart, ReadOpinionItem } from "./types";

export interface FriendBox {
  part: ReadEvidencePart;
  /// The exchange under whose records the box stands: the one that gave the
  /// part.
  under: string;
  /// Every exchange on the reader's list that asked this friend.
  askedBy: string[];
}

/// The direct read of each friend, by person and friend, kept while the page is
/// open. It is open once the person asked for it with **Read there**.
const kept = new Map<string, Map<string, ListState>>();

export function forgetDirectReads(subject: string): void {
  kept.delete(subject);
}

export function directRead(subject: string, friend: string): ListState {
  let ofSubject = kept.get(subject);
  if (!ofSubject) kept.set(subject, (ofSubject = new Map()));
  let list = ofSubject.get(friend);
  if (!list) ofSubject.set(friend, (list = newList(friend, subject)));
  return list;
}

/// One box for each friend, from the first part that answered, or the first one
/// when none did. An exchange that the reader reads directly has no box.
export function friendBoxes(lists: ListState[]): FriendBox[] {
  const direct = new Set(lists.map((list) => list.exchange));
  const boxes = new Map<string, FriendBox>();
  for (const list of lists) {
    for (const part of list.parts) {
      if (direct.has(part.source)) continue;
      const box = boxes.get(part.source);
      if (!box) {
        boxes.set(part.source, { part, under: list.exchange, askedBy: [list.exchange] });
        continue;
      }
      box.askedBy.push(list.exchange);
      if (box.part.outcome !== "ok" && part.outcome === "ok") {
        box.part = part;
        box.under = list.exchange;
      }
    }
  }
  return [...boxes.values()];
}

/// The direct read of a box, once it has given something.
const loaded = (list: ListState) => (list.records.pages.length > 0 ? list : undefined);

/// What a box shows, for the warnings of the view.
export function boxRead(subject: string, { part }: FriendBox): ReadOfExchange {
  const list = loaded(directRead(subject, part.source));
  if (list) {
    return {
      state: "read",
      records: rowsOf(list.records).map((row) => row.item),
      opinions: rowsOf(list.opinions).map((row) => row.item),
    };
  }
  return {
    state: part.outcome === "ok" ? "read" : "failed",
    records: part.records ?? [],
    opinions: part.opinions ?? [],
  };
}

/// Adds what a box shows to what the page shows.
export function addShown(shown: Shown, read: ReadOfExchange): void {
  for (const item of read.records) {
    const key = recordKey(item);
    if (key !== undefined) shown.records.add(key);
  }
  for (const item of read.opinions) {
    const key = opinionKey(item);
    if (key !== undefined) shown.opinions.add(key);
  }
}

/// An item that the owner of the friend removed is not checked either, and
/// reading there gives nothing more of it.
const unread = (item: ReadEvidenceItem | ReadOpinionItem) =>
  item.state === "not-checked" && item.removed_at_secs === undefined;

const somethingNotChecked = (part: ReadEvidencePart) =>
  (part.records ?? []).some(unread) || (part.opinions ?? []).some(unread);

/// What the box says of a friend that was not read directly.
function partEls(part: ReadEvidencePart, source: string, earlier: Shown): HTMLElement[] {
  if (part.outcome !== "ok") {
    const reason = sourceErrorWords(part.outcome);
    return [text("p", t("view-friend-no-answer", { reason }), "view-friend-no-answer")];
  }
  const totals = totalsLine(part.totals);
  const out = [...(totals ? [totals] : []), ...partItems(part, source, earlier)];
  if (part.truncated || somethingNotChecked(part)) {
    out.push(text("p", t("view-friend-not-all"), "view-friend-not-all"));
  }
  return out;
}

const complete = (part: ReadEvidencePart) =>
  part.outcome === "ok" && !part.truncated && !somethingNotChecked(part);

export interface BoxPlace {
  subject: string;
  /// What stands higher up on the page.
  earlier: Shown;
  /// Draws the whole part of the view again when a direct read moves on.
  redraw: () => void;
}

/// Reads the friend directly. Only the person starts this, because the friend
/// then learns who is asking.
function readThere(place: BoxPlace, friend: string): HTMLElement {
  return button(t("view-friend-read-there"), "view-friend-read", () => {
    openList(directRead(place.subject, friend));
  });
}

export function friendBoxEl(box: FriendBox, place: BoxPlace): HTMLElement {
  const { part, under, askedBy } = box;
  const name = exchangeName(part.source, under);
  const el = document.createElement("section");
  el.className = "view-friend";
  el.dataset.source = part.source;
  el.appendChild(text("h6", t("view-friend-heading", { name }), "view-friend-name"));
  if (askedBy.length > 1) {
    const names = askedBy.map((did) => exchangeName(did)).join(", ");
    el.appendChild(text("p", t("view-friend-asked-by", { names }), "view-friend-asked-by"));
  }
  const list = directRead(place.subject, part.source);
  list.watchers.add(place.redraw);
  const read = loaded(list);
  if (part.outcome === "ok" || read) {
    el.appendChild(text("p", t("view-friend-no-group-check"), "view-friend-no-group-check"));
  }
  if (read) {
    el.append(...listParts(read, place.earlier));
    return el;
  }
  // The part stays until the direct read has given something.
  el.append(...partEls(part, name, place.earlier));
  if (list.open) el.append(...statusPart(list));
  else if (!complete(part)) el.appendChild(readThere(place, part.source));
  return el;
}
