/// What this node found when it compared a received quote with its own
/// records.

import { text } from "../../dom";
import { shortAddress } from "../../groups/words";
import { t } from "../../i18n/i18n";
import { call } from "../../rpc";
import { categoryLabel } from "../../taxonomy/taxonomy";

export interface QuoteChecks {
  home_exchange?: { kind?: string; address?: string; issuing?: string };
  category?: { expected?: string };
  transfers?: Array<{ commitment_id: string; result: string; warnings?: string[] }>;
}

export function appendQuoteChecks(
  card: HTMLElement,
  checks?: QuoteChecks,
  answersWant = false,
): void {
  const exchange = exchangeLine(checks?.home_exchange);
  if (exchange) card.appendChild(exchange);
  if (checks?.category) {
    const message = categoryMessage(checks.category.expected, answersWant);
    card.appendChild(text("p", message, "quote-category-check"));
  }
}

/// Names the expected category when the node sent one.
function categoryMessage(expected: string | undefined, answersWant: boolean): string {
  if (!expected) {
    return answersWant ? t("quote-category-differs-want") : t("quote-category-differs");
  }
  const category = categoryLabel(expected);
  return answersWant
    ? t("quote-category-differs-want-named", { category })
    : t("quote-category-differs-named", { category });
}

function exchangeLine(found: QuoteChecks["home_exchange"]): HTMLElement | null {
  const line = (message: string) =>
    text("p", message, `quote-exchange-check quote-exchange-${found?.kind}`);
  switch (found?.kind) {
    case "same":
      return namedLine(line, (exchange) => t("quote-exchange-same", { exchange }), found.address ?? "");
    case "differs":
      return found.issuing
        ? namedLine(line, (exchange) => t("quote-exchange-differs", { exchange }), found.issuing)
        : line(t("quote-exchange-added"));
    case "none":
      return line(t("quote-exchange-none"));
    case "not-checked":
      return line(t("quote-exchange-not-checked"));
    default:
      return null;
  }
}

/// Shows the short address first, and the person's own label for the exchange
/// once it is read.
function namedLine(
  line: (message: string) => HTMLElement,
  wording: (exchange: string) => string,
  address: string,
): HTMLElement {
  const drawn = line(wording(shortAddress(address)));
  void (async () => {
    try {
      const res = await call<{ sources?: Array<{ did: string; label?: string }> }>(
        "exchange.sources",
      );
      const label = res.sources?.find((source) => source.did === address)?.label;
      if (label) drawn.textContent = wording(label);
    } catch {
      /* keep the short address */
    }
  })();
  return drawn;
}
