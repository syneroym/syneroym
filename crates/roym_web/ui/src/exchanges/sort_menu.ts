// The sort menu of the Exchanges search: For you (personal rank), Relevance
// and Newest.

import { field, select } from "../dom";
import { t } from "../i18n/i18n";
import type { FindSort } from "./query_builder";

export interface SortMenu {
  element: HTMLElement;
  sort: () => FindSort;
}

export function buildSortMenu(): SortMenu {
  const menu = select(
    [
      ["for-you", t("exchanges-sort-for-you")],
      ["relevance", t("exchanges-sort-relevance")],
      ["newest", t("exchanges-sort-newest")],
    ],
    "for-you",
  );
  menu.className = "exchanges-sort";
  return {
    element: field(t("exchanges-sort-heading"), menu),
    sort: () => menu.value as FindSort,
  };
}
