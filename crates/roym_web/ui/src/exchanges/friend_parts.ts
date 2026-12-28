// What the friend exchanges of one exchange gave a search, and a button to
// search each of them directly.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { exchangeName } from "./exchange_names";
import type { FindResult, FriendRef, SourceOutcome } from "./search";
import { sourceErrorWords } from "./source_errors";

/// What a direct search of one friend starts with.
export type FriendSearch = () => { kind?: "offer" | "want"; text?: string };

/// Lines for the friends whose results may be missing: they did not answer,
/// were not asked, or have more than they sent. When none of them has such a
/// line but the answering exchange's own results already fill the page, one
/// line says where the friends' results are.
export function renderFriendParts(
  host: HTMLElement,
  outcome: SourceOutcome,
  result: Pick<FindResult, "hits" | "hitsTruncated">,
  search: FriendSearch,
): void {
  if (outcome.friends.length === 0) return;
  const lines = outcome.friends.flatMap((friend) => {
    const words = friendWords(outcome, friend);
    return words ? [friendRow(outcome.source, friend, words, search)] : [];
  });
  if (lines.length === 0) {
    const anyShown = result.hits.some((hit) =>
      hit.sources.some((source) => source.via === outcome.source),
    );
    if (anyShown || !result.hitsTruncated) return;
    lines.push(text("p", t("exchanges-friends-after-own"), "friends-after-own"));
    lines.push(...outcome.friends.map((friend) => friendRow(outcome.source, friend, "", search)));
  }
  const block = document.createElement("div");
  block.className = "friend-parts";
  block.dataset.source = outcome.source;
  block.append(...lines);
  host.appendChild(block);
}

/// The words for one friend's line, or nothing when its results are all here.
function friendWords(outcome: SourceOutcome, friend: FriendRef): string | null {
  const name = exchangeName(friend.address, outcome.source);
  const part = outcome.parts.find((candidate) => candidate.source === friend.address);
  if (!part) return t("exchanges-friend-line-not-asked", { friend: name });
  if (part.outcome !== "ok") {
    return t("exchanges-friend-line-error", { friend: name, reason: sourceErrorWords(part.outcome) });
  }
  return part.truncated ? t("exchanges-friend-line-more", { friend: name }) : null;
}

function friendRow(
  askedBy: string,
  friend: FriendRef,
  words: string,
  search: FriendSearch,
): HTMLElement {
  const row = document.createElement("div");
  row.className = "friend-part-line";
  row.dataset.friend = friend.address;
  row.title = friend.address;
  const label = words || exchangeName(friend.address, askedBy);
  const button = text("button", t("exchanges-search-friend"), "button search-friend") as HTMLButtonElement;
  const view = document.createElement("div");
  view.className = "friend-browse";
  const panel = document.createElement("div");
  const results = document.createElement("div");
  view.append(panel, results);
  button.onclick = async () => {
    const { createExchangeBrowse } = await import("../shop/exchange_browse");
    const chosen = search();
    await createExchangeBrowse({
      source: friend.address,
      kind: chosen.kind,
      panel,
      results,
      onBusy: (busy) => {
        button.disabled = busy;
      },
    }).setText(chosen.text);
  };
  row.append(text("span", label, "friend-part-words"), button, view);
  return row;
}
