import { afterEach, describe, expect, it, vi } from "vitest";
import { stubRpc } from "../../testing/stub-rpc";
import { renderQuote } from "./quote";
import type { QuoteChecks } from "./quote_checks";

const ADDRESS = "did:key:z6MkExchangeAddress1234567890";
const SHORT = "did:key:z…34567890";

const lineText = (card: HTMLElement, selector: string) =>
  card.querySelector(selector)?.textContent?.replace(/[\u2068\u2069]/g, "");
const exchangeText = (card: HTMLElement) => lineText(card, ".quote-exchange-check");
const categoryText = (card: HTMLElement) => lineText(card, ".quote-category-check");

describe("the checks of a received quote", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("draws one line for each exchange result", () => {
    stubRpc({ "exchange.sources": () => ({ sources: [] }) });
    const cases: Array<[QuoteChecks["home_exchange"], string]> = [
      [
        { kind: "same", address: ADDRESS },
        `Exchange: ${SHORT}. You got this promise in a deal from the same exchange.`,
      ],
      [
        { kind: "differs", issuing: ADDRESS },
        `Check before you accept: you got this promise in a deal from ${SHORT}. This quote does not name that exchange.`,
      ],
      [
        { kind: "differs" },
        "Check before you accept: this quote names an exchange. The deal in which you got this promise named none.",
      ],
      [{ kind: "none" }, "This quote names no exchange, like the deal in which you got this promise."],
      [
        { kind: "not-checked" },
        "Roym cannot check the exchange of this quote. The deal in which this promise was made is not on your node.",
      ],
    ];

    for (const [home_exchange, expected] of cases) {
      const card = renderQuote({ checks: { home_exchange } });
      expect(exchangeText(card)).toBe(expected);
    }
  });

  it("replaces the short address with the person's own label", async () => {
    stubRpc({ "exchange.sources": () => ({ sources: [{ did: ADDRESS, label: "Our market" }] }) });

    const card = renderQuote({ checks: { home_exchange: { kind: "same", address: ADDRESS } } });

    await vi.waitFor(() => expect(exchangeText(card)).toContain("Exchange: Our market."));
  });

  it("keeps the short address when the sources cannot be read", async () => {
    const calls = stubRpc({ "exchange.sources": () => new Error("no sources") });

    const card = renderQuote({ checks: { home_exchange: { kind: "same", address: ADDRESS } } });

    await vi.waitFor(() => expect(calls).toHaveLength(1));
    expect(exchangeText(card)).toContain(`Exchange: ${SHORT}.`);
  });

  it("names the want and its category when a bid has another category", () => {
    stubRpc({});
    const bid = renderQuote({
      answers: { kind: "want" },
      checks: { category: { expected: "agriculture" } },
    });
    expect(categoryText(bid)).toBe(
      "Check before you accept: the category of this quote is not Agriculture, the category of your want.",
    );
  });

  it("warns about another category, and draws nothing without checks", () => {
    const differs = renderQuote({ checks: { category: { expected: "agriculture" } } });
    expect(categoryText(differs)).toBe(
      "Check before you accept: the category of this quote is not Agriculture, the category of the offering you chose.",
    );
    expect(differs.querySelector(".quote-exchange-check")).toBeNull();

    const unnamed = renderQuote({ checks: { category: {} } });
    expect(categoryText(unnamed)).toBe(
      "Check before you accept: the category of this quote is not the category of the offering you chose.",
    );

    const plain = renderQuote({});
    expect(plain.querySelector(".quote-exchange-check")).toBeNull();
    expect(plain.querySelector(".quote-category-check")).toBeNull();
  });
});
