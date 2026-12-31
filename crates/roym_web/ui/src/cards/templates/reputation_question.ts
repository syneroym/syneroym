/// Renders a card with a question about a person.
///
/// The card holds no name and no hash. Every value is textContent.

import { formatDateTime } from "../../i18n/format";
import { t } from "../../i18n/i18n";

export interface ReputationQuestionData {
  question_id?: string;
  expires_at_secs?: number;
}

export function renderReputationQuestion(data?: ReputationQuestionData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-reputation-question";

  const title = document.createElement("h3");
  title.textContent = t("reputation-question-title");
  card.appendChild(title);

  if (typeof data?.expires_at_secs === "number") {
    const until = document.createElement("p");
    until.className = "reputation-question-until";
    until.textContent = t("reputation-question-until", { time: formatDateTime(data.expires_at_secs) });
    card.appendChild(until);
  }
  return card;
}
