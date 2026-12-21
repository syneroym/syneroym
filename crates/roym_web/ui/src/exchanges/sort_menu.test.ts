import { afterEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { renderExchanges } from "../screens/exchanges";
import { buildSortMenu } from "./sort_menu";

afterEach(async () => {
  vi.unstubAllGlobals();
  await activate("en");
});

function findReply(hits: unknown[]) {
  return {
    run_id: "run",
    outcomes: [],
    hits,
    hits_truncated: false,
    refused: [],
    refused_truncated: false,
  };
}

function searchHit(id: string, issuer: string) {
  return {
    intent_id: id,
    record_id: `rec_${id}`,
    issuer,
    title: id,
    summary: "",
    lang: "en",
    translations: [],
    categories: ["clothing"],
    conversation_address: "did:key:zConv",
    status: "active",
    verified: true,
    revocation_status: "good",
    age_secs: 1,
    sources: [],
    versions_differ: false,
  };
}

describe("the Exchanges sort menu", () => {
  it("offers For you, Relevance and Newest, with For you first", () => {
    const menu = buildSortMenu();
    const select = menu.element.querySelector<HTMLSelectElement>(".exchanges-sort")!;
    expect([...select.options].map((option) => option.value)).toEqual([
      "for-you",
      "relevance",
      "newest",
    ]);
    expect(menu.sort()).toBe("for-you");
  });

  it("sends relevance for For you and re-ranks contacts first", async () => {
    const calls = stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "contacts.list": () => [{ person_did: "did:key:zContact", favourite: true }],
      "transaction.counterparties": () => ({ dids: [] }),
      "exchange.find": () => findReply([
        searchHit("int_other", "did:key:zOther"),
        searchHit("int_contact", "did:key:zContact"),
      ]),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".search-hit")).toHaveLength(2));
    const find = calls.find((entry) => entry.method === "exchange.find");
    expect((find?.params.query as Record<string, unknown>).sort).toBe("relevance");
    expect(
      [...host.querySelectorAll<HTMLElement>(".search-hit")].map((card) => card.dataset.listingId),
    ).toEqual(["int_contact", "int_other"]);
  });

  it("sends newest and does not re-rank for Newest", async () => {
    const calls = stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "contacts.list": () => [{ person_did: "did:key:zContact", favourite: true }],
      "transaction.counterparties": () => ({ dids: [] }),
      "exchange.find": () => findReply([
        searchHit("int_other", "did:key:zOther"),
        searchHit("int_contact", "did:key:zContact"),
      ]),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLSelectElement>(".exchanges-sort")!.value = "newest";
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".search-hit")).toHaveLength(2));
    const find = calls.find((entry) => entry.method === "exchange.find");
    expect((find?.params.query as Record<string, unknown>).sort).toBe("newest");
    expect(
      [...host.querySelectorAll<HTMLElement>(".search-hit")].map((card) => card.dataset.listingId),
    ).toEqual(["int_other", "int_contact"]);
  });

  it("shows the cut message on a cut search", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "contacts.list": () => [],
      "transaction.counterparties": () => ({ dids: [] }),
      "exchange.find": () => ({
        ...findReply([searchHit("int_a", "did:key:zA")]),
        hits_truncated: true,
        outcomes: [{ source: "did:key:s1", verified: 1, refused: 0, truncated: true }],
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hits-truncated")).not.toBeNull());
    expect(host.querySelector(".hits-truncated")?.textContent).toContain("More results exist");
  });

  it("shows the busy message when a source answers rate-limited", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "contacts.list": () => [],
      "transaction.counterparties": () => ({ dids: [] }),
      "exchange.find": () => ({
        ...findReply([]),
        outcomes: [
          {
            source: "did:key:s1",
            verified: 0,
            refused: 0,
            error: { kind: "refused", code: -32602, message: "rate-limited" },
          },
        ],
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".source-error-reason")).not.toBeNull());
    expect(host.querySelector(".source-error-reason")?.textContent).toBe(
      "This exchange is busy. Try again later.",
    );
  });
});
