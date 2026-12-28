import { afterEach, describe, expect, it, vi } from "vitest";
import type { MergedHit } from "../exchanges/search";
import { rememberFriends } from "../exchanges/exchange_names";
import { renderHitCard } from "../exchanges/hit_card";
import { activate } from "../i18n/i18n";
import { setTabOpener } from "../navigation";
import { stubRpc } from "../testing/stub-rpc";
import { renderExchanges } from "./exchanges";

const HIT: MergedHit = {
  intent_id: "int_1",
  record_id: "rec_1",
  issuer: "did:key:zListingOwner",
  title: "Jam",
  summary: "",
  categories: ["gardening"],
  conversation_address: "did:key:zConversation",
  status: "active",
  verified: true,
  revocation_status: "none",
  age_secs: 10,
  sources: [],
  versions_differ: false,
  lang: "en",
  translations: [],
  can_agree_as_listed: true,
};

afterEach(async () => {
  vi.unstubAllGlobals();
  setTabOpener(null);
  await activate("en");
});

describe("a search hit's actions", () => {
  it("names a friend through its exchange label with a short address", () => {
    const asked = "did:key:zAsked";
    const friend = "did:key:h7wy1f7qpqh89eo5km8ugxk4rptd9m4h5mnqo6zt1mb59ooj4t9hx4sy";
    rememberFriends([{ source: asked, friends: [{ address: friend, label: "Far Guild" }] }]);
    const hit: MergedHit = {
      ...HIT,
      sources: [
        {
          source: friend,
          record_id: "rec_1",
          received_at_secs: 0,
          via: asked,
          membership: null,
        },
      ],
    };
    const card = renderHitCard(hit, "run-friend");
    const line = card.querySelector(".hit-through-friend");
    expect(line?.textContent).toBe(
      "Found at Far Guild (did:key:h…4t9hx4sy), through did:key:zAsked",
    );
    expect(line?.getAttribute("title")).toContain(friend);
  });

  it("a hit shows its price and product unit", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": () => ({
        run_id: "run-price",
        outcomes: [],
        hits: [
          {
            ...HIT,
            price: { currency: "INR", model: "fixed", amount_minor: 120_000 },
            unit: "piece",
          },
        ],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-price")).not.toBeNull());
    const price = host.querySelector(".hit-price")?.textContent ?? "";
    expect(price).toContain("1,200");
    expect(price).toContain("piece");
  });

  it("Open shop and Open open the shop tab with the signed address", async () => {
    const opened = vi.fn().mockResolvedValue(undefined);
    setTabOpener(opened);
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": () => ({
        run_id: "run-open",
        outcomes: [],
        hits: [{ ...HIT, shop_address: "did:key:zShop" }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-open-shop")).not.toBeNull());

    host.querySelector<HTMLButtonElement>(".hit-open-shop")!.click();
    expect(opened).toHaveBeenCalledWith("shop", {
      ownerDid: "did:key:zListingOwner",
      shopAddress: "did:key:zShop",
    });
    host.querySelector<HTMLButtonElement>(".hit-open")!.click();
    expect(opened).toHaveBeenCalledWith("shop", {
      ownerDid: "did:key:zListingOwner",
      shopAddress: "did:key:zShop",
      intentId: "int_1",
    });
  });
});
