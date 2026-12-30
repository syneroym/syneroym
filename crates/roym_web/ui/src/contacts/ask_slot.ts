// The place under the home exchange notice where a person asks their contacts
// about the other party. It starts closed. The code behind it loads apart from
// the screens.

import { errText, text } from "../dom";
import { loadReputationTexts, t } from "../i18n/i18n";

/// The people whose part is open, kept while the page is open so that a redraw
/// does not close it.
const opened = new Set<string>();

function load(host: HTMLElement, subject: string): void {
  Promise.all([import("./ask_panel"), loadReputationTexts()])
    .then(([{ renderAskPanel }]) => {
      if (opened.has(subject)) renderAskPanel(host, subject);
    })
    .catch((err: unknown) => {
      if (opened.has(subject)) host.replaceChildren(text("p", errText(err), "error-text"));
    });
}

export function askSlot(subject: string): HTMLElement {
  const box = document.createElement("div");
  box.className = "ask-part";
  if (!subject) return box;
  const body = document.createElement("div");
  const toggle = document.createElement("button");
  toggle.type = "button";
  toggle.className = "button ask-open";
  toggle.textContent = t("contact-ask-open");
  toggle.onclick = () => {
    if (opened.delete(subject)) {
      body.replaceChildren();
    } else {
      opened.add(subject);
      load(body, subject);
    }
  };
  box.append(toggle, body);
  if (opened.has(subject)) load(body, subject);
  return box;
}
