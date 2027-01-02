import { t } from "../../i18n/i18n";

export interface EepReissueRefusalData {
  version?: number;
  reason?: string;
  endorsement?: string | null;
}

export function renderEepReissueRefusal(data?: EepReissueRefusalData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-eep-reissue-refusal";
  const title = document.createElement("h3");
  title.textContent = t("eep-reissue-refusal-card-title");
  card.appendChild(title);
  const line = document.createElement("p");
  line.className = "eep-reissue-refusal-line";
  line.textContent = t("eep-reissue-refusal-card-line", {
    version: String(data?.version ?? 1),
    reason: data?.reason ?? "",
  });
  card.appendChild(line);
  return card;
}
