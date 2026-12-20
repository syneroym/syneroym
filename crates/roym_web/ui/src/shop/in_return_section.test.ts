import { afterEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { answerFor, DEFAULT_QUERY } from "../testing/shop";
import { renderFilterPanel } from "./filter_panel";

afterEach(async () => {
  await activate("en");
});

describe("the in-return filter section", () => {
  it("sends currency, eep and goods entries when chosen", () => {
    const calls: Array<Record<string, unknown>> = [];
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: answerFor([]),
      query: DEFAULT_QUERY,
      onQuery: (query) => calls.push(query as unknown as Record<string, unknown>),
    });
    expect(host.querySelector(".in-return-section")).not.toBeNull();
    const currency = host.querySelector<HTMLInputElement>(".in-return-currency")!;
    currency.checked = true;
    currency.dispatchEvent(new Event("change"));
    expect(calls.at(-1)?.in_return).toEqual([{ kind: "currency", methods: [] }]);

    const eep = host.querySelector<HTMLInputElement>(".in-return-eep")!;
    eep.checked = true;
    eep.dispatchEvent(new Event("change"));
    expect(calls.at(-1)?.in_return).toEqual([
      { kind: "currency", methods: [] },
      { kind: "eep" },
    ]);

    const picker = host.querySelector<HTMLElement>(".in-return-categories")!;
    const filter = picker.querySelector<HTMLInputElement>(".picker-filter")!;
    filter.value = "grain";
    filter.dispatchEvent(new Event("input", { bubbles: true }));
    picker.querySelector<HTMLElement>(".picker-option")!.click();
    expect(calls.at(-1)?.in_return).toEqual([
      { kind: "currency", methods: [] },
      { kind: "eep" },
      { kind: "goods-or-service", categories: ["grain"] },
    ]);
  });

  it("changes include_unpriced when the price checkbox changes", () => {
    const calls: Array<Record<string, unknown>> = [];
    const host = document.createElement("div");
    renderFilterPanel(host, {
      answer: answerFor([]),
      query: DEFAULT_QUERY,
      onQuery: (query) => calls.push(query as unknown as Record<string, unknown>),
    });
    const box = host.querySelector<HTMLInputElement>(".shop-include-unpriced")!;
    box.checked = true;
    box.dispatchEvent(new Event("change"));
    expect(calls.at(-1)?.include_unpriced).toBe(true);
  });
});
