// The shop and exchange filter side panel: category, attribute facets,
// price, sort and a search box. Every action makes one browse call; typing
// never calls until Search is pressed.

import { checkbox, field, input, select, text } from "../dom";
import { t } from "../i18n/i18n";
import { currencyMinorExponent, minorToDecimal, MoneyInputError, toMinorUnits } from "../money";
import { attributeByCode, attributeLabel, categoryLabel, choiceLabel } from "../taxonomy/taxonomy";
import type { AttributeFilter, BrowseAnswer, BrowseQuery, PriceFilter } from "./browse_client";
import { inReturnSection } from "./in_return_section";

export interface FilterPanelInput {
  answer: BrowseAnswer;
  query: BrowseQuery;
  onQuery: (query: BrowseQuery) => void;
  /// The caller may hold its own search box (the Exchanges tab does), so the
  /// panel can leave its own out.
  search?: boolean;
}

function nextPage(query: BrowseQuery): BrowseQuery["page"] {
  return { size: query.page?.size ?? 20 };
}

function withoutAttribute(query: BrowseQuery, code: string): AttributeFilter[] {
  return (query.attributes ?? []).filter((filter) => filter.code !== code);
}

function selectedValues(query: BrowseQuery, code: string): Array<string | number | boolean> {
  const filter = (query.attributes ?? []).find((entry) => entry.code === code);
  if (!filter) return [];
  return filter.op === "eq" ? [filter.value] : filter.op === "in" ? filter.values : [];
}

function facetValue(code: string, value: string): string | number | boolean {
  const definition = attributeByCode(code);
  switch (definition?.value.type) {
    case "number":
      return Number(value);
    case "yes-no":
      return value === "true";
    default:
      return value;
  }
}

function countWord(count: number, atLeast: boolean): string {
  return atLeast ? t("shop-facet-at-least", { count }) : String(count);
}

function attributeSection(
  host: HTMLElement,
  facet: BrowseAnswer["facets"]["attributes"][number],
  query: BrowseQuery,
  onQuery: (query: BrowseQuery) => void,
  atLeast: boolean,
): void {
  const section = document.createElement("div");
  section.className = "shop-facet";
  section.appendChild(text("h4", attributeLabel(facet.code), "shop-facet-heading"));
  const chosen = new Set(selectedValues(query, facet.code));
  for (const value of facet.values) {
    const typed = facetValue(facet.code, value.code);
    const { wrap, box } = checkbox(
      `${choiceLabel(facet.code, value.code)} (${countWord(value.count, atLeast)})`,
      chosen.has(typed),
    );
    box.dataset.code = facet.code;
    box.dataset.value = value.code;
    const choose = () => {
      const selected = new Set<string | number | boolean>();
      const all = box.parentElement?.parentElement?.querySelectorAll<HTMLInputElement>(
        `input[data-code="${facet.code}"]`,
      );
      all?.forEach((entry) => {
        if (entry.checked && entry.dataset.value !== undefined) {
          selected.add(facetValue(facet.code, entry.dataset.value));
        }
      });
      const attributes = withoutAttribute(query, facet.code);
      if (selected.size > 0) {
        attributes.push({ op: "in", code: facet.code, values: [...selected] });
      }
      onQuery({ ...query, attributes, page: nextPage(query) });
    };
    box.onchange = choose;
    section.appendChild(wrap);
  }
  host.appendChild(section);
}

function priceSection(
  host: HTMLElement,
  query: BrowseQuery,
  onQuery: (query: BrowseQuery) => void,
): void {
  const section = document.createElement("div");
  section.className = "shop-facet shop-price";
  section.appendChild(text("h4", t("shop-filter-price"), "shop-facet-heading"));
  const current = query.price;
  const exponent = current ? currencyMinorExponent(current.currency) : undefined;
  const decimal = (minor: number | undefined) =>
    minor === undefined
      ? ""
      : exponent === undefined
        ? String(minor)
        : minorToDecimal(minor, exponent);
  const currency = input(t("shop-filter-currency"), current?.currency ?? "");
  currency.className = "shop-filter-currency";
  const min = input(t("shop-filter-min"), decimal(current?.min_minor));
  min.className = "shop-filter-min";
  const max = input(t("shop-filter-max"), decimal(current?.max_minor));
  max.className = "shop-filter-max";
  const error = text("p", "", "shop-filter-error");
  const apply = text("button", t("shop-filter-apply"), "button shop-filter-apply") as HTMLButtonElement;
  apply.onclick = () => {
    error.textContent = "";
    const code = currency.value.trim().toUpperCase();
    if (code === "" && min.value.trim() === "" && max.value.trim() === "") {
      onQuery({ ...query, price: undefined, page: nextPage(query) });
      return;
    }
    const exponent = currencyMinorExponent(code);
    if (exponent === undefined) {
      error.textContent = t("shop-filter-bad-currency");
      return;
    }
    try {
      const price: PriceFilter = { currency: code };
      if (min.value.trim() !== "") price.min_minor = toMinorUnits(min.value, exponent);
      if (max.value.trim() !== "") price.max_minor = toMinorUnits(max.value, exponent);
      onQuery({ ...query, price, page: nextPage(query) });
    } catch (err) {
      error.textContent = err instanceof MoneyInputError ? err.message : String(err);
    }
  };
  const unpriced = checkbox(t("shop-filter-include-unpriced"), query.include_unpriced === true);
  unpriced.box.className = "shop-include-unpriced";
  unpriced.box.onchange = () => {
    onQuery({
      ...query,
      include_unpriced: unpriced.box.checked || undefined,
      page: nextPage(query),
    });
  };
  section.append(
    field(t("shop-filter-currency"), currency),
    field(t("shop-filter-min"), min),
    field(t("shop-filter-max"), max),
    apply,
    unpriced.wrap,
    error,
  );
  host.appendChild(section);
}

/// Draws the panel from one browse answer. A new answer redraws it, so the
/// facet counts stay current.
export function renderFilterPanel(host: HTMLElement, panel: FilterPanelInput): void {
  const { answer, query, onQuery } = panel;
  host.replaceChildren();
  host.className = "shop-filter-panel";
  host.appendChild(text("h3", t("shop-filter-heading"), "shop-filter-heading"));

  if (panel.search !== false) {
    const searchText = input(t("shop-search-placeholder"), query.text ?? "");
    searchText.className = "shop-search";
    const search = text("button", t("shop-search"), "button shop-search-button") as HTMLButtonElement;
    const runSearch = () => {
      const value = searchText.value.trim();
      onQuery({
        ...query,
        text: value === "" ? undefined : value,
        page: nextPage(query),
      });
    };
    search.onclick = runSearch;
    searchText.onkeydown = (event) => {
      if (event.key === "Enter") runSearch();
    };
    host.append(searchText, search);
  }

  const category = select(
    [
      ["", t("shop-filter-all-categories")],
      ...answer.facets.categories
        .filter((facet) => facet.count > 0)
        .map((facet): [string, string] => [facet.code, categoryLabel(facet.code)]),
    ],
    query.category ?? "",
  );
  category.className = "shop-filter-category";
  category.onchange = () => {
    onQuery({
      ...query,
      category: category.value === "" ? undefined : category.value,
      page: nextPage(query),
    });
  };
  host.appendChild(field(t("shop-filter-category"), category));
  host.appendChild(inReturnSection(query, onQuery));

  for (const facet of answer.facets.attributes) {
    attributeSection(host, facet, query, onQuery, answer.truncated.facets);
  }

  priceSection(host, query, onQuery);

  const sort = select(
    [
      ["relevance", t("shop-sort-relevance")],
      ["newest", t("shop-sort-newest")],
      ["price-asc", t("shop-sort-price-asc")],
      ["price-desc", t("shop-sort-price-desc")],
    ],
    query.sort ?? "newest",
  );
  sort.className = "shop-filter-sort";
  const sortHint = text("p", "", "shop-filter-sort-hint");
  sort.onchange = () => {
    const value = sort.value as NonNullable<BrowseQuery["sort"]>;
    if ((value === "price-asc" || value === "price-desc") && !query.price) {
      sort.value = query.sort ?? "newest";
      sortHint.textContent = t("shop-sort-needs-price");
      return;
    }
    sortHint.textContent = "";
    onQuery({ ...query, sort: value, page: nextPage(query) });
  };
  host.appendChild(field(t("shop-filter-sort"), sort));
  host.appendChild(sortHint);
}
