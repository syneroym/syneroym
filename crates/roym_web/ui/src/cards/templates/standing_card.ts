/// Renders a card of numbers that a person states about themself.
///
/// A card from somebody else holds no numbers: they are read in the view of the
/// person. Only the sender's own copy says what was shown. Every value is
/// textContent.

import { formatNumber, formatUtcDate } from "../../i18n/format";
import { t } from "../../i18n/i18n";
import { formatMinor } from "../../money";

export interface StandingCardData {
  first_agreement_at_secs?: number;
  agreements?: number;
  distinct_counterparties?: number;
  outstanding?: { currency?: string; total_minor?: number }[];
}

export function renderStandingCard(data?: StandingCardData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-standing";

  const title = document.createElement("h3");
  title.textContent = t("standing-card-title");
  card.appendChild(title);

  if (data && typeof data.agreements === "number") {
    for (const line of standingLines(data)) {
      const p = document.createElement("p");
      p.className = "standing-line";
      p.textContent = line;
      card.appendChild(p);
    }
  }
  return card;
}

/// The lines of the numbers, as a card and the view both say them.
export function standingLines(data: StandingCardData): string[] {
  const lines = [
    t("standing-card-deals", {
      count: formatNumber(data.agreements ?? 0),
      others: formatNumber(data.distinct_counterparties ?? 0),
    }),
  ];
  if (typeof data.first_agreement_at_secs === "number") {
    lines.push(t("standing-card-first", { date: formatUtcDate(data.first_agreement_at_secs) }));
  }
  const totals = (data.outstanding ?? []).flatMap((row) =>
    typeof row.currency === "string" && typeof row.total_minor === "number"
      ? [formatMinor(row.total_minor, row.currency)]
      : [],
  );
  lines.push(
    totals.length
      ? t("standing-card-owes", { totals: totals.join(", ") })
      : t("standing-card-owes-nothing"),
  );
  return lines;
}
