import { afterEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { renderFilterPanel } from "./filter_panel";
import { answerFor, DEFAULT_QUERY } from "../testing/shop";

function panels() {
  const answer = answerFor([]);
  answer.facets = {
    categories: [{ code: "clothing", count: 2 }],
    attributes: [
      {
        code: "fabric",
        values: [
          { code: "cotton", count: 2 },
          { code: "silk", count: 1 },
        ],
      },
    ],
  };
  return answer;
}

afterEach(async () => {
  await activate("en");
});

describe("the shop filter panel", () => {
  it("draws each facet with its count", () => {
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: panels(),
      query: DEFAULT_QUERY,
      onQuery: () => {},
    });
    const text = host.textContent ?? "";
    expect(text).toContain("Category");
    expect(text).toContain("Fabric");
    expect(text).toContain("(2)");
    expect(text).toContain("(1)");
  });

  it("marks a truncated facet count as at least", () => {
    const answer = panels();
    answer.truncated.facets = true;
    const host = document.createElement("div");
    renderFilterPanel(host, { answer, query: DEFAULT_QUERY, onQuery: () => {} });
    expect(host.textContent).toContain("at least 2");
  });

  it("builds an in filter for the chosen values from one tick", () => {
    const calls: unknown[] = [];
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: panels(),
      query: DEFAULT_QUERY,
      onQuery: (query) => calls.push(query),
    });
    const box = host.querySelector<HTMLInputElement>(
      '.shop-facet input[data-code="fabric"][data-value="cotton"]',
    )!;
    box.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    box.dispatchEvent(new Event("change", { bubbles: true }));
    expect(calls).toHaveLength(1);
    const query = calls[0] as { attributes: unknown[] };
    expect(query.attributes).toEqual([{ op: "in", code: "fabric", values: ["cotton"] }]);
  });

  it("says why a price sort needs a currency first", () => {
    const calls: unknown[] = [];
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: panels(),
      query: DEFAULT_QUERY,
      onQuery: (query) => calls.push(query),
    });
    const sort = host.querySelector<HTMLSelectElement>(".shop-filter-sort")!;
    sort.value = "price-asc";
    sort.dispatchEvent(new Event("change"));
    expect(calls).toHaveLength(0);
    expect(host.querySelector(".shop-filter-sort-hint")?.textContent).toContain("currency");
    expect(sort.value).toBe("newest");
  });

  it("needs a currency to apply a price", () => {
    const calls: Array<Record<string, unknown>> = [];
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: panels(),
      query: DEFAULT_QUERY,
      onQuery: (query) => calls.push(query as Record<string, unknown>),
    });
    const apply = host.querySelector<HTMLButtonElement>(".shop-filter-apply")!;
    host.querySelector<HTMLInputElement>(".shop-filter-min")!.value = "10";
    apply.click();
    expect(calls).toHaveLength(0);
    expect(host.querySelector(".shop-filter-error")?.textContent).toContain("INR");

    host.querySelector<HTMLInputElement>(".shop-filter-currency")!.value = "INR";
    host.querySelector<HTMLInputElement>(".shop-filter-min")!.value = "10";
    apply.click();
    expect(calls).toHaveLength(1);
    expect(calls[0]?.["price"]).toEqual({ currency: "INR", min_minor: 1_000 });
  });

  it("makes no call while typing until Search is pressed", () => {
    const calls: unknown[] = [];
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: panels(),
      query: DEFAULT_QUERY,
      onQuery: (query) => calls.push(query),
    });
    const search = host.querySelector<HTMLInputElement>(".shop-search")!;
    search.value = "kurta";
    search.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
    expect(calls).toHaveLength(0);
    host.querySelector<HTMLButtonElement>(".shop-search-button")!.click();
    expect(calls).toHaveLength(1);
    expect((calls[0] as { text: string }).text).toBe("kurta");
  });
});
