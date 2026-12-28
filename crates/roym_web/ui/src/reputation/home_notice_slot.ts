// Where a screen puts the home exchange notice. The notice's own code loads
// apart from the screens, which every page load carries.

import type { HomeNoticeInput } from "./home_notice";

/// An empty place that the notice fills once its code has loaded.
export function homeNoticeSlot(input: HomeNoticeInput): HTMLElement {
  const slot = document.createElement("div");
  void import("./home_notice").then(({ homeNotice }) => {
    slot.appendChild(homeNotice(input));
  });
  return slot;
}
