// The exchange where a person found something travels with them to the
// enquiry and to the tap, however they got to the offering.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { renderHitCard } from "../exchanges/hit_card";
import type { MergedHit } from "../exchanges/search";
import { activate } from "../i18n/i18n";
import { setTabOpener, type ShopTabState } from "../navigation";
import { createExchangeBrowse } from "../shop/exchange_browse";
import { answerFor, checkFor, envelopeFor, offerPayload, resultFor } from "../testing/shop";
import { stubRpc } from "../testing/stub-rpc";
import { renderShop } from "./shop";

const OWNER = "did:key:zOwner";
const SHOP = "did:key:zShop";
const FOUND = "did:key:zExchangeWhereItWasFound";

const page = () => ({
  answer: answerFor([resultFor("int_1")]),
  checks: [checkFor("int_1")],
});

const storefront = {
  name: "Bob's shop",
  lang: "en",
  about: { lang: "en", text: "Cotton things" },
  images: [],
  collections: [],
  featured: ["int_1"],
  shop_address: SHOP,
};

function stubEverything() {
  return stubRpc({
    "exchange.shop-call": () => ({ envelope: envelopeFor(storefront) }),
    "storefront.verify": () => ({ verified: true, issuer: OWNER, payload: storefront }),
    "exchange.shop-browse": page,
    "exchange.browse-source": page,
    "intent.verify": () => ({
      verified: true,
      issuer: OWNER,
      payload: offerPayload({ intent_id: "int_1" }),
      can_agree_as_listed: true,
    }),
    "conversation.open": () => ({ conversation_id: "conv_1" }),
    "enquiry.set": () => ({}),
    "exchange.sources": () => ({ sources: [] }),
    "exchange.probe-info": () => ({ name: "Guild" }),
  });
}

function openedTabs() {
  const opened = vi.fn().mockResolvedValue(undefined);
  setTabOpener(opened);
  return opened;
}

const lastState = (opened: ReturnType<typeof openedTabs>) =>
  opened.mock.calls.at(-1)?.[1] as ShopTabState & { preFill?: { foundAt?: string } };

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  vi.unstubAllGlobals();
  setTabOpener(null);
});

describe("opening the shop from an exchange's answer", () => {
  const hit: MergedHit = {
    intent_id: "int_1",
    record_id: "rec_1",
    issuer: OWNER,
    title: "Jam",
    summary: "",
    lang: "en",
    translations: [],
    categories: [],
    conversation_address: "did:key:zOwnerConv",
    status: "active",
    verified: true,
    revocation_status: "none",
    age_secs: 1,
    sources: [{ source: FOUND }] as unknown as MergedHit["sources"],
    versions_differ: false,
    shop_address: SHOP,
  };

  it.each([".hit-open-shop", ".hit-open"])("from a search hit's %s", (button) => {
    stubEverything();
    const opened = openedTabs();
    renderHitCard(hit, "run_1").querySelector<HTMLButtonElement>(button)!.click();
    expect(lastState(opened).foundAt).toBe(FOUND);
  });

  it.each([".shop-result-open-shop", ".shop-result-open"])(
    "from an exchange's own list, %s",
    async (button) => {
      stubEverything();
      const opened = openedTabs();
      const panel = document.createElement("div");
      const results = document.createElement("div");
      await createExchangeBrowse({
        source: FOUND,
        kind: "offer",
        panel,
        results,
        onBusy: () => {},
      }).setText(undefined);
      results.querySelector<HTMLButtonElement>(button)!.click();
      expect(lastState(opened).foundAt).toBe(FOUND);
    },
  );
});

describe("the shop tab", () => {
  const state = (foundAt?: string): ShopTabState => ({
    ownerDid: OWNER,
    shopAddress: SHOP,
    ...(foundAt ? { foundAt } : {}),
  });

  async function shop(initial: ShopTabState): Promise<HTMLElement> {
    const host = document.createElement("div");
    await renderShop(host, initial);
    return host;
  }

  const click = (host: HTMLElement, selector: string) =>
    host.querySelector<HTMLButtonElement>(selector)!.click();

  /// Ask from `selector`, and give what the message composer is filled with.
  async function asked(host: HTMLElement, selector: string): Promise<string | undefined> {
    const opened = openedTabs();
    click(host, selector);
    await vi.waitFor(() => expect(opened).toHaveBeenCalled());
    return lastState(opened).preFill?.foundAt;
  }

  /// Agree as listed with the button `selector`, and give what was sent.
  async function tapped(
    host: HTMLElement,
    selector: string,
    calls: ReturnType<typeof stubEverything>,
  ): Promise<unknown> {
    click(host, selector);
    await vi.waitFor(() => expect(host.querySelector(".as-listed-send")).not.toBeNull());
    click(host, ".as-listed-send");
    await vi.waitFor(() => expect(calls.some((c) => c.method === "enquiry.set")).toBe(true));
    return calls.filter((c) => c.method === "enquiry.set").at(-1)!.params.found_at;
  }

  it.each([
    ["a section", ".shop-section"],
    ["all offerings", ".shop-offerings"],
  ])("keeps it for a result in %s", async (_name, place) => {
    const calls = stubEverything();
    const host = await shop(state(FOUND));
    expect(await asked(host, `${place} .shop-result-ask`)).toBe(FOUND);
    expect(await tapped(host, `${place} .shop-result-agree`, calls)).toBe(FOUND);
  });

  it.each([
    ["a section", ".shop-section"],
    ["all offerings", ".shop-offerings"],
  ])("keeps it on an offering page opened from %s", async (_name, place) => {
    const calls = stubEverything();
    const host = await shop(state(FOUND));
    click(host, `${place} .shop-result-open`);
    await vi.waitFor(() => expect(host.querySelector(".shop-offering-ask")).not.toBeNull());
    expect(await asked(host, ".shop-offering-ask")).toBe(FOUND);
    expect(await tapped(host, ".shop-offering-agree", calls)).toBe(FOUND);
  });

  it("keeps it on the offering opened from a search, and after Back", async () => {
    stubEverything();
    const host = await shop({ ...state(FOUND), intentId: "int_1", envelope: envelopeFor(offerPayload({ intent_id: "int_1" })) });
    expect(await asked(host, ".shop-offering-ask")).toBe(FOUND);
    click(host, ".shop-offering-back");
    await vi.waitFor(() => expect(host.querySelector(".shop-result-ask")).not.toBeNull());
    expect(await asked(host, ".shop-offerings .shop-result-ask")).toBe(FOUND);
  });

  it("sends none for a shop that was opened by hand", async () => {
    const calls = stubEverything();
    const host = await shop(state());
    expect(await asked(host, ".shop-offerings .shop-result-ask")).toBeUndefined();
    expect(await tapped(host, ".shop-offerings .shop-result-agree", calls)).toBeUndefined();
  });
});
