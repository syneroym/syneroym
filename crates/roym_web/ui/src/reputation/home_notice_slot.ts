// Where a screen puts the home exchange notice. The notice's own code loads
// apart from the screens, which every page load carries, so the first line is
// drawn here.

import { text } from "../dom";
import { shortAddress } from "../groups/words";
import { loadReputationTexts, t } from "../i18n/i18n";
import type { HomeNoticeInput } from "./home_notice";

function firstLine(content: string): HTMLElement {
  return text("p", content, "home-notice-where");
}

/// The notice for one deal that the person can still agree to. It says at once
/// where opinions will be published, says more when the exchange answers, and
/// never stands in the way of agreeing.
export function homeNoticeSlot(input: HomeNoticeInput): HTMLElement {
  const box = document.createElement("div");
  box.className = "home-notice";
  const home = input.homeExchange;
  if (!home) {
    box.appendChild(firstLine(t("home-notice-none")));
    return box;
  }
  const name = shortAddress(home);
  box.appendChild(firstLine(t("home-notice-checking", { name })));
  void Promise.all([import("./home_notice"), loadReputationTexts()])
    .then(([{ homeNoticeLines }]) => homeNoticeLines(home, input))
    .catch(() => [firstLine(t("home-notice-unchecked", { name }))])
    .then((lines) => box.replaceChildren(...lines));
  return box;
}
