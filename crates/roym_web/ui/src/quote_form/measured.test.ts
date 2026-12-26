import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { openQuoteForm } from "./form";
import { termsToMeasure } from "./measured";

describe("termsToMeasure", () => {
  it("adds the offering of an enquiry", () => {
    const card = { card_type: "enquiry", data: { intent_id: "int_asked" } };
    expect(termsToMeasure({ scope: "s" }, card)).toEqual({ scope: "s", intent_id: "int_asked" });
  });

  it("takes the demanded offering before the enquiry's", () => {
    const card = {
      card_type: "enquiry",
      data: { intent_id: "int_asked", demand_intent_id: "int_demanded" },
    };
    expect(termsToMeasure({}, card)).toEqual({ intent_id: "int_demanded" });
  });

  it("takes the offering of a quote's own terms", () => {
    const card = { card_type: "quote", data: { terms: { intent_id: "int_quoted" } } };
    expect(termsToMeasure({}, card)).toEqual({ intent_id: "int_quoted" });
  });

  it("leaves the terms alone when the card names no offering", () => {
    const terms = { scope: "s" };
    expect(termsToMeasure(terms, { card_type: "enquiry", data: {} })).toBe(terms);
  });
});

describe("the size line of a quote form", () => {
  beforeEach(async () => {
    await activate("en");
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("measures the terms with the enquiry's offering", async () => {
    let measured: Record<string, unknown> | undefined;
    stubRpc({
      "quote.measure": (params) => {
        measured = (params as { terms: Record<string, unknown> }).terms;
        return { bytes: 10, limit: 100, details: [], fits: true, mailbox_fits: true };
      },
    });

    const anchor = document.createElement("div");
    const request = {
      record_id: "rec_req",
      card_type: "enquiry",
      data: { intent_id: "int_asked" },
    };
    void openQuoteForm(anchor, request, "conv1", async () => {});
    const set = (cls: string, value: string) => {
      const input = anchor.querySelector<HTMLInputElement>(cls)!;
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
    };
    set(".quote-scope-input", "Lesson");
    set(".quote-currency-input", "EUR");
    set(".quote-amount-input", "100");
    set(".quote-payee-input", "Alice");
    await vi.advanceTimersByTimeAsync(300);

    expect(measured?.intent_id).toBe("int_asked");
  });
});
