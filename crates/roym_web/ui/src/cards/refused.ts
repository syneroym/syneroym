import { t } from "../i18n/i18n";

/// The reasons that have words of their own in place of the code.
function ownWords(reason?: string): string | undefined {
  // A card of a contact question cannot be checked again after an import.
  if (reason === "contact-card-from-backup") return t("card-from-backup");
  if (reason === "transfer-card-from-backup") return t("card-from-backup");
  if (reason === "signer-not-sender") return t("card-signer-not-sender");
  return undefined;
}

/// A card whose signature or envelope could not be verified by this node.
/// Shown so the person knows a card was received, but never rendered as
/// a valid card or treated as an offer.
export function renderRefusedCard(type: string, version: number, reason?: string): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-refused";
  card.setAttribute("data-verified", "false");

  const title = document.createElement("h3");
  title.textContent = t("card-refused-title", { type, version: String(version) });
  card.appendChild(title);

  const words = ownWords(reason);
  const desc = document.createElement("p");
  desc.className = "refused-notice";
  desc.textContent = words ?? t("card-refused-notice");
  card.appendChild(desc);

  if (reason && !words) {
    const reasonEl = document.createElement("p");
    reasonEl.className = "refused-reason";
    reasonEl.textContent = t("card-refused-reason", { reason });
    card.appendChild(reasonEl);
  }

  return card;
}
