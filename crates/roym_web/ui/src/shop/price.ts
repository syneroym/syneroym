// One price line for a result card or an offering page.

import { t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { unitLabel } from "../taxonomy/taxonomy";
import type { PriceView } from "./payload";

export function modelWords(model: string): string {
  switch (model) {
    case "per-hour":
      return t("price-model-per-hour");
    case "per-unit":
      return t("price-model-per-unit");
    default:
      return t("price-model-quote-only");
  }
}

export function priceWords(view: PriceView, unit?: string | null): string {
  if (view.kind === "model") return modelWords(view.model);
  const amount = formatMinor(view.amountMinor, view.currency);
  const withUnit = unit ? t("shop-unit-price", { amount, unit: unitLabel(unit) }) : amount;
  return view.from ? t("shop-price-from", { amount: withUnit }) : withUnit;
}
