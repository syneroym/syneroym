// The button in a direct chat by which a person shows one of their deals, or
// numbers about all of them. The form behind it loads apart from the chat.

import { errText, text } from "../dom";
import { loadReputationTexts, t } from "../i18n/i18n";

export interface ShowSlot {
  button: HTMLButtonElement;
  /// Where the form opens, outside the part of the chat that is drawn again.
  host: HTMLElement;
}

export function showSlot(conversation: string, onSent: () => Promise<void>): ShowSlot {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "button button-secondary show-record-button";
  button.textContent = t("show-record-open");
  const host = document.createElement("div");
  const close = () => host.replaceChildren();
  button.onclick = () => {
    if (host.hasChildNodes()) return close();
    Promise.all([import("./show_form"), loadReputationTexts()])
      .then(([{ renderShowForm }]) => renderShowForm(host, conversation, { onSent, close }))
      .catch((err: unknown) => host.replaceChildren(text("p", errText(err), "error-text")));
  };
  return { button, host };
}
