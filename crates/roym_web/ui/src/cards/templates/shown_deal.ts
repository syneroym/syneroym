/// Renders a card by which a person shows one of their deals.
///
/// A card from somebody else holds no deal: it is read in the view of the
/// person. Only the sender's own copy says what was shown. Every value is
/// textContent.

import { readContactNamesWithAddress } from "../../contacts/names";
import { shortAddress } from "../../groups/words";
import { formatUtcDate } from "../../i18n/format";
import { t } from "../../i18n/i18n";

export interface ShownDealData {
  agreement?: string;
  other_did?: string;
  formed_at_secs?: number;
}

export function renderShownDeal(data?: ShownDealData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-shown-deal";

  const title = document.createElement("h3");
  title.textContent = t("shown-deal-title");
  card.appendChild(title);

  if (typeof data?.other_did === "string" && typeof data.formed_at_secs === "number") {
    const { other_did: did, formed_at_secs: formed } = data;
    const words = (other: string) =>
      t("shown-deal-you", { other, date: formatUtcDate(formed) });
    const line = document.createElement("p");
    line.className = "shown-deal-kept";
    line.textContent = words(shortAddress(did));
    void readContactNamesWithAddress().then((nameOf) => {
      line.textContent = words(nameOf(did));
    });
    card.appendChild(line);
  }
  return card;
}
