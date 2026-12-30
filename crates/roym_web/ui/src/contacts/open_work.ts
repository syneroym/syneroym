// The screens that hold a choice of the person are marked, so that a redraw of
// a thread waits until the choice is gone.

import type { FeedEvent } from "../events";

export function markOpenWork(root: HTMLElement, busy: boolean): void {
  const mark = root.querySelector(":scope > .contact-begun");
  if (!busy) {
    mark?.remove();
  } else if (!mark) {
    const marker = document.createElement("span");
    marker.className = "contact-begun";
    marker.hidden = true;
    root.appendChild(marker);
  }
}

/// Whether a feed event can have brought a new card.
export function bringsCard(event: FeedEvent): boolean {
  if ("reload" in event) return true;
  return event.kind === "transaction.card" || (event.kinds?.includes("transaction.card") ?? false);
}
