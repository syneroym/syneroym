// The "What I can give" part of the filter panel: money, EEPs, or goods and
// services by category, sent as the query's `in_return` entries.

import { checkbox, text } from "../dom";
import { t } from "../i18n/i18n";
import { categoryPicker } from "../taxonomy/category_picker";
import type { BrowseQuery, GiveEntry } from "./browse_client";

function entriesFor(query: BrowseQuery): {
  currency: boolean;
  eep: boolean;
  goods: string[];
} {
  const entries = query.in_return ?? [];
  return {
    currency: entries.some((entry) => entry.kind === "currency"),
    eep: entries.some((entry) => entry.kind === "eep"),
    goods: entries.flatMap((entry) =>
      entry.kind === "goods-or-service" ? entry.categories : [],
    ),
  };
}

function entriesFrom(currency: boolean, eep: boolean, goods: string[]): GiveEntry[] {
  const entries: GiveEntry[] = [];
  if (currency) entries.push({ kind: "currency", methods: [] });
  if (eep) entries.push({ kind: "eep" });
  if (goods.length > 0) entries.push({ kind: "goods-or-service", categories: goods });
  return entries;
}

export function inReturnSection(
  query: BrowseQuery,
  onQuery: (query: BrowseQuery) => void,
): HTMLElement {
  const section = document.createElement("div");
  section.className = "shop-facet in-return-section";
  section.appendChild(text("h4", t("shop-filter-in-return"), "shop-facet-heading"));
  const current = entriesFor(query);
  const currency = checkbox(t("shop-filter-in-return-currency"), current.currency);
  currency.box.className = "in-return-currency";
  const eep = checkbox(t("shop-filter-in-return-eep"), current.eep);
  eep.box.className = "in-return-eep";
  section.append(currency.wrap, eep.wrap);

  let currencyValue = current.currency;
  let eepValue = current.eep;
  let goodsValue = current.goods;
  const apply = () => {
    const entries = entriesFrom(currencyValue, eepValue, goodsValue);
    onQuery({
      ...query,
      in_return: entries.length > 0 ? entries : undefined,
      page: { size: query.page?.size ?? 20 },
    });
  };
  currency.box.onchange = () => {
    currencyValue = currency.box.checked;
    apply();
  };
  eep.box.onchange = () => {
    eepValue = eep.box.checked;
    apply();
  };
  const goods = categoryPicker({
    className: "in-return-categories",
    max: 8,
    selected: current.goods,
    onChange: (codes) => {
      goodsValue = codes;
      apply();
    },
  });
  section.append(
    text("span", t("shop-filter-in-return-goods"), "in-return-goods-label"),
    goods.root,
  );
  return section;
}
