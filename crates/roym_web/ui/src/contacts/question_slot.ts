// The two places where a person answers a contact: the notice at the top of
// Messages, and the question card in a chat. The code behind them loads apart
// from the screens.

import { errText, text } from "../dom";
import { loadReputationTexts } from "../i18n/i18n";
import type { QuestionCardData } from "./types";

type Panel = typeof import("./question_panel");

function load(host: HTMLElement, draw: (panel: Panel) => void): HTMLElement {
  Promise.all([import("./question_panel"), loadReputationTexts()])
    .then(([panel]) => draw(panel))
    .catch((err: unknown) => host.replaceChildren(text("p", errText(err), "error-text")));
  return host;
}

export function questionNotice(): HTMLElement {
  const box = document.createElement("div");
  box.className = "contact-notice";
  return load(box, ({ renderQuestionNotice }) => renderQuestionNotice(box));
}

/// What a question card says under itself, to the person who got it or sent it.
export function questionCardSlot(card: {
  direction: "incoming" | "outgoing";
  issuer?: string;
  data?: Record<string, unknown>;
}): HTMLElement {
  const box = document.createElement("div");
  box.className = "contact-question-card";
  const data = (card.data ?? {}) as QuestionCardData;
  const asker = card.direction === "incoming" ? card.issuer : undefined;
  return load(box, ({ renderQuestionCard }) => renderQuestionCard(box, data, asker));
}
