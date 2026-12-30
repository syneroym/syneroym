/// Renders a card with one part of an answer about a person.
///
/// The card holds no deal and no opinion: those are read in their own place.
/// Every value is textContent.

import { t } from "../../i18n/i18n";

export interface ReputationAnswerData {
  part?: number;
  of?: number;
  kind?: "deal" | "opinion";
}

export function renderReputationAnswer(data?: ReputationAnswerData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-reputation-answer";

  const title = document.createElement("h3");
  title.textContent = t("reputation-answer-title");
  card.appendChild(title);

  if (typeof data?.part === "number" && typeof data.of === "number") {
    const line = document.createElement("p");
    line.className = "reputation-answer-part";
    const args = { part: data.part, of: data.of };
    line.textContent =
      data.kind === "opinion"
        ? t("reputation-answer-part-opinion", args)
        : t("reputation-answer-part-deal", args);
    card.appendChild(line);
  }
  return card;
}
