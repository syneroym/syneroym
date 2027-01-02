import { t } from "../../i18n/i18n";

export interface EepEndorsementData {
  from_did?: string;
  to_did?: string;
  version?: number;
}

export function renderEepEndorsement(data?: EepEndorsementData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-eep-endorsement";
  const title = document.createElement("h3");
  title.textContent = t("eep-endorsement-card-title");
  card.appendChild(title);
  const line = document.createElement("p");
  line.className = "eep-endorsement-line";
  line.textContent = t("eep-endorsement-card-line", {
    from: data?.from_did ?? "",
    to: data?.to_did ?? "",
    version: String(data?.version ?? 1),
  });
  card.appendChild(line);
  return card;
}
