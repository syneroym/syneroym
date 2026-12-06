import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { formatMinor } from "../money";
import { stubRpc } from "../testing/stub-rpc";
import { RpcError } from "../rpc";
import { renderShop } from "./shop";
import {
  answerFor,
  checkFor,
  envelopeFor,
  offerPayload,
  resultFor,
} from "../testing/shop";
import type { BrowseAnswer } from "../shop/browse_client";

const OWNER = "did:key:zOwner";
const SHOP = "did:key:zShop";
const STATE = { ownerDid: OWNER, shopAddress: SHOP };

function storefront(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    name: "Bob's shop",
    lang: "en",
    about: { lang: "en", text: "Cotton things" },
    images: [],
    collections: [],
    featured: [],
    shop_address: SHOP,
    ...overrides,
  };
}

interface StubShop {
  storefront?: Record<string, unknown> | "not-found";
  browse: (query: Record<string, unknown>) => unknown;
}

function stubShop(shop: StubShop) {
  let browses = 0;
  stubRpc({
    "directory.shop-call": () => {
      if (shop.storefront === "not-found") {
        return new RpcError(-32602, "not found", "Other", { code: "record-not-found" });
      }
      return { envelope: envelopeFor(shop.storefront ?? storefront()) };
    },
    "storefront.verify": () => ({
      verified: true,
      issuer: OWNER,
      payload: typeof shop.storefront === "object" ? shop.storefront : storefront(),
    }),
    "directory.shop-browse": (params) => {
      browses += 1;
      return shop.browse((params as { query: Record<string, unknown> }).query);
    },
  });
  return () => browses;
}

function page(results: Array<ReturnType<typeof resultFor>>, extras: Partial<BrowseAnswer> = {}) {
  return {
    answer: answerFor(results, extras),
    checks: results.map((result) => checkFor(result.intent_id)),
  };
}

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the shop page", () => {
  it("draws the storefront, its sections and all offerings", async () => {
    const calls = stubShop({
      storefront: storefront({
        collections: [{ name: { lang: "en", text: "Summer" }, intent_ids: ["int_1"] }],
        featured: ["int_1"],
      }),
      browse: () => page([resultFor("int_1")]),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    expect(host.querySelector(".shop-name")?.textContent).toBe("Bob's shop");
    expect(host.textContent).toContain("Cotton things");
    expect(host.textContent).toContain("Summer");
    // The featured section is open; the collection waits for a tap.
    expect(host.querySelectorAll(".shop-result")).toHaveLength(2);
    expect(calls()).toBe(2);
    host.querySelectorAll<HTMLButtonElement>(".shop-section-toggle")[1]!.click();
    await vi.waitFor(() => expect(calls()).toBe(3));
  });

  it("shows all offerings when the person has no storefront", async () => {
    stubShop({
      storefront: "not-found",
      browse: () => page([resultFor("int_1")]),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    expect(host.textContent).toContain("has not saved a shop page");
    expect(host.querySelectorAll(".shop-result")).toHaveLength(1);
  });

  it("asks for More and does not count an id from the next page as missing", async () => {
    const ids = ["int_a", "int_b"];
    stubShop({
      storefront: storefront({ featured: ids }),
      browse: (query) => {
        if (!Array.isArray(query["intent_ids"])) return page([]);
        if (query["page"] && (query["page"] as { cursor?: string }).cursor) {
          return page([resultFor("int_b")]);
        }
        return page([resultFor("int_a")], { next_cursor: "newest.1.int_a" });
      },
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    await vi.waitFor(() => expect(host.querySelector(".shop-section .shop-result")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".shop-section .shop-more")!.click();
    await vi.waitFor(() =>
      expect(host.querySelectorAll(".shop-section .shop-result")).toHaveLength(2),
    );
    expect(host.querySelector(".shop-section-missing")).toBeNull();
  });

  it("counts an id the section never answered as no longer offered", async () => {
    stubShop({
      storefront: storefront({ featured: ["int_a", "int_b"] }),
      browse: (query) =>
        Array.isArray(query["intent_ids"]) ? page([resultFor("int_a")]) : page([]),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    await vi.waitFor(() => expect(host.querySelector(".shop-section-missing")).not.toBeNull());
    expect(host.querySelector(".shop-section-missing")?.textContent).toContain("1 offering");
  });

  it("does not say no match when the page was cut", async () => {
    stubShop({
      browse: () => page([], { truncated: { results: true, facets: false } }),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    expect(host.querySelector(".shop-no-offerings")).toBeNull();
    expect(host.querySelector(".shop-truncated")).not.toBeNull();
  });

  it("shows the matching variant's price after a size filter", async () => {
    const payload = offerPayload({
      variants: [
        { variant_id: "m", label: { lang: "en", text: "Size M" }, attributes: [], amount_minor: 120_000 },
        { variant_id: "l", label: { lang: "en", text: "Size L" }, attributes: [], amount_minor: 130_000 },
      ],
      price: { currency: "INR", model: "fixed", amount_minor: 120_000, tax_included: true },
    });
    const result = resultFor("int_1", { envelope: envelopeFor(payload), variant_ids: ["l"] });
    stubShop({
      browse: () => ({
        answer: answerFor([result]),
        checks: [checkFor("int_1", { variant_ids: ["l"] })],
      }),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    const price = host.querySelector(".shop-result-price")?.textContent ?? "";
    expect(price).toContain(formatMinor(130_000, "INR"));
    expect(price).not.toContain("from");
    expect(host.querySelector(".shop-result")?.getAttribute("data-variant-ids")).toBe("l");
  });

  it("makes no call while typing in the shop search until Search", async () => {
    const calls = stubShop({ browse: () => page([]) });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    expect(calls()).toBe(1);
    const search = host.querySelector<HTMLInputElement>(".shop-search")!;
    search.value = "kurta";
    search.dispatchEvent(new Event("input"));
    expect(calls()).toBe(1);
    host.querySelector<HTMLButtonElement>(".shop-search-button")!.click();
    await vi.waitFor(() => expect(calls()).toBe(2));
  });

  it("opens the offering page when the tab carries an id", async () => {
    let browses = 0;
    let resolves = 0;
    const payload = offerPayload({ intent_id: "int_1" });
    stubRpc({
      "directory.shop-call": (params) => {
        if ((params as { method: string }).method === "shop.resolve") {
          resolves += 1;
          return { envelope: envelopeFor(payload) };
        }
        throw new Error("unexpected shop call");
      },
      "intent.verify": () => ({
        verified: true,
        issuer: OWNER,
        payload,
        can_agree_as_listed: true,
      }),
      "directory.shop-browse": () => {
        browses += 1;
        return page([]);
      },
    });
    const host = document.createElement("div");
    await renderShop(host, { ...STATE, intentId: "int_1" });
    expect(host.querySelector(".shop-offering-title")?.textContent).toBe("Cotton kurta");
    expect(host.querySelector(".shop-offering-back")).not.toBeNull();
    expect(resolves).toBe(1);
    expect(browses).toBe(0);
  });

  it("opens the offering page without a resolve call when the tab carries an envelope", async () => {
    let resolves = 0;
    const payload = offerPayload({ intent_id: "int_1" });
    stubRpc({
      "directory.shop-call": () => {
        resolves += 1;
        return { envelope: envelopeFor(payload) };
      },
      "intent.verify": () => ({
        verified: true,
        issuer: OWNER,
        payload,
        can_agree_as_listed: true,
      }),
    });
    const host = document.createElement("div");
    await renderShop(host, {
      ...STATE,
      intentId: "int_1",
      envelope: envelopeFor(payload),
    });
    expect(host.querySelector(".shop-offering-title")?.textContent).toBe("Cotton kurta");
    expect(resolves).toBe(0);
  });

  it("keeps a section's error when More fails", async () => {
    stubShop({
      storefront: storefront({ featured: ["int_a", "int_b"] }),
      browse: (query) => {
        const cursor = (query["page"] as { cursor?: string } | undefined)?.cursor;
        if (cursor) return new Error("the shop timed out");
        return page([resultFor("int_a")], { next_cursor: "newest.1.int_a" });
      },
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    await vi.waitFor(() => expect(host.querySelector(".shop-section .shop-result")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".shop-section .shop-more")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-section-error")).not.toBeNull());
    expect(host.querySelector(".shop-section-error")?.textContent).toContain("timed out");
  });

  it("does not double a section's cards when it is reopened after a failed More", async () => {
    stubShop({
      storefront: storefront({ featured: ["int_a", "int_b"] }),
      browse: (query) => {
        const cursor = (query["page"] as { cursor?: string } | undefined)?.cursor;
        if (cursor) return new Error("the shop timed out");
        return page([resultFor("int_a")], { next_cursor: "newest.1.int_a" });
      },
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    await vi.waitFor(() => expect(host.querySelector(".shop-section .shop-result")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".shop-section .shop-more")!.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-section-error")).not.toBeNull());
    const toggle = host.querySelector<HTMLButtonElement>(".shop-section-toggle")!;
    toggle.click();
    toggle.click();
    await vi.waitFor(() => expect(host.querySelector(".shop-section .shop-result")).not.toBeNull());
    expect(host.querySelectorAll(".shop-section .shop-result")).toHaveLength(1);
  });

  it("makes no call for a section with no ids", async () => {
    const calls = stubShop({
      storefront: storefront({
        collections: [{ name: { lang: "en", text: "Empty shelf" }, intent_ids: [] }],
      }),
      browse: () => page([resultFor("int_1")]),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    expect(host.textContent).not.toContain("Empty shelf");
    expect(calls()).toBe(1);
  });

  it("says a storefront could not be checked when its signature fails", async () => {
    stubRpc({
      "directory.shop-call": () => ({ envelope: envelopeFor(storefront()) }),
      "storefront.verify": () => ({ verified: false }),
      "directory.shop-browse": () => page([resultFor("int_1")]),
    });
    const host = document.createElement("div");
    await renderShop(host, STATE);
    expect(host.querySelector(".shop-no-storefront")?.textContent).toContain(
      "could not be reached",
    );
    expect(host.textContent).not.toContain("has not saved a shop page");
  });
});
