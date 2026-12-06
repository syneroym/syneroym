import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { setTabOpener } from "../navigation";
import { renderOfferingPage } from "../shop/offering_page";
import { shownResults } from "../shop/browse_client";
import { renderResults } from "../shop/results_list";
import { answerFor, checkFor, envelopeFor, offerPayload, resultFor } from "../testing/shop";
import { stubRpc } from "../testing/stub-rpc";

const OWNER = "did:key:zOwner";
const SHOP = "did:key:zShop";

function openedTabs() {
  const opened = vi.fn().mockResolvedValue(undefined);
  setTabOpener(opened);
  return opened;
}

function descriptionOf(opened: ReturnType<typeof openedTabs>): string {
  const initial = opened.mock.calls[0]?.[1] as {
    preFill?: { description?: string };
  };
  return initial?.preFill?.description ?? "";
}

const VARIANTS = [
  {
    variant_id: "m",
    label: { lang: "en", text: "Size M" },
    attributes: [],
    amount_minor: 120_000,
  },
];

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  setTabOpener(null);
});

describe("the Ask action", () => {
  it("fills the description with the title and the chosen kind", async () => {
    const payload = offerPayload({ intent_id: "int_kurta", variants: VARIANTS });
    stubRpc({
      "intent.verify": () => ({
        verified: true,
        issuer: OWNER,
        payload,
        can_agree_as_listed: true,
      }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
    });
    const opened = openedTabs();
    const host = document.createElement("div");
    await renderOfferingPage(
      host,
      {
        ownerDid: OWNER,
        shopAddress: SHOP,
        intentId: "int_kurta",
        envelope: envelopeFor(payload),
        canAgreeAsListed: true,
      },
      () => {},
    );
    const radio = host.querySelector<HTMLInputElement>(
      'input[name="shop-offering-ask-variant"][value="m"]',
    )!;
    radio.click();
    radio.dispatchEvent(new Event("change", { bubbles: true }));
    host.querySelector<HTMLButtonElement>(".shop-offering-ask")!.click();
    await vi.waitFor(() => expect(opened).toHaveBeenCalled());
    const description = descriptionOf(opened);
    expect(description).toContain("Cotton kurta");
    expect(description).toContain("Size M");
  });

  it("opens the payload's conversation, not the shop address", async () => {
    const result = resultFor("int_1");
    const answer = answerFor([result]);
    const page = shownResults(answer, [checkFor("int_1")]);
    let address = "";
    stubRpc({
      "conversation.open": (params) => {
        address = (params as { address: string }).address;
        return { conversation_id: "conv_1" };
      },
    });
    const opened = openedTabs();
    const host = document.createElement("div");
    renderResults(host, page, answer, { onOpen: () => {} });
    host.querySelector<HTMLButtonElement>(".shop-result-ask")!.click();
    await vi.waitFor(() => expect(opened).toHaveBeenCalled());
    expect(address).toBe("did:key:zOwnerConv");
    expect(address).not.toBe(SHOP);
  });

  it("names the one variant a filter matched on a result card", async () => {
    const payload = offerPayload({ intent_id: "int_1", variants: VARIANTS });
    const result = resultFor("int_1", { envelope: envelopeFor(payload) });
    const answer = answerFor([result]);
    const page = shownResults(answer, [checkFor("int_1", { variant_ids: ["m"] })]);
    stubRpc({
      "conversation.open": () => ({ conversation_id: "conv_1" }),
    });
    const opened = openedTabs();
    const host = document.createElement("div");
    renderResults(host, page, answer, { onOpen: () => {} });
    host.querySelector<HTMLButtonElement>(".shop-result-ask")!.click();
    await vi.waitFor(() => expect(opened).toHaveBeenCalled());
    expect(descriptionOf(opened)).toContain("Size M");
  });

  it("shows Ask alone on a slot offering", async () => {
    const payload = offerPayload({
      intent_id: "int_kurta",
      extension: { id: "scheduling", version: 1 },
    });
    stubRpc({
      "intent.verify": () => ({
        verified: true,
        issuer: OWNER,
        payload,
        can_agree_as_listed: true,
      }),
    });
    const host = document.createElement("div");
    await renderOfferingPage(
      host,
      {
        ownerDid: OWNER,
        shopAddress: SHOP,
        intentId: "int_kurta",
        envelope: envelopeFor(payload),
        canAgreeAsListed: true,
      },
      () => {},
    );
    expect(host.querySelector(".shop-offering-ask")).not.toBeNull();
    expect(host.querySelector(".shop-offering-agree")).toBeNull();
  });
});
