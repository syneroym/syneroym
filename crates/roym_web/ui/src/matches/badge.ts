// The unseen match count on the Matches tab. It lives in the main script so
// the tab bar can say there is something new before the lazy screen loads.

import { onFeed } from "../events";
import { call } from "../rpc";

export interface MatchesBadge {
  element: HTMLElement;
  stop: () => void;
}

export function createMatchesBadge(): MatchesBadge {
  const element = document.createElement("span");
  element.className = "matches-badge";
  element.hidden = true;
  let generation = 0;

  const refresh = async (): Promise<void> => {
    const mine = ++generation;
    try {
      const res = await call<{ unseen?: number }>("inbox.list", { limit: 1 });
      if (mine !== generation) return;
      const unseen = Number(res.unseen ?? 0);
      element.hidden = unseen <= 0;
      element.textContent = unseen > 0 ? String(unseen) : "";
    } catch {
      if (mine === generation) {
        element.hidden = true;
        element.textContent = "";
      }
    }
  };

  const stopFeed = onFeed((event) => {
    if (
      "reload" in event ||
      event.kind === "inbox.match" ||
      event.kinds?.includes("inbox.match")
    ) {
      void refresh();
    }
  });
  const onChanged = () => void refresh();
  window.addEventListener("roym-matches-changed", onChanged);
  void refresh();

  return {
    element,
    stop: () => {
      stopFeed();
      window.removeEventListener("roym-matches-changed", onChanged);
    },
  };
}
