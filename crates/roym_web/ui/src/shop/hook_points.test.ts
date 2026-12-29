import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate, t } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { renderShop } from "../screens/shop";
import { stubRpc } from "../testing/stub-rpc";
import { setTargetsForTest } from "../translation/translation";
import { renderResults } from "./results_list";
import { drawWantText } from "../wants/want_text";
import { opinionCard } from "../reputation/opinion_card";
import { opinionItem } from "../testing/opinion";
import {
  answerFor,
  checkFor,
  envelopeFor,
  offerPayload,
  resultFor,
} from "../testing/shop";

const OWNER = "did:key:zOwner";
const SHOP = "did:key:zShop";
const STATE = { ownerDid: OWNER, shopAddress: SHOP };

beforeEach(async () => {
  await activate("hi");
  setTargetsForTest(["hi"]);
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  setTargetsForTest([]);
});

function cardHost(): HTMLElement {
  const result = resultFor("int_1", { envelope: envelopeFor(offerPayload()) });
  const host = document.createElement("div");
  renderResults(
    host,
    {
      shown: [
        {
          intentId: "int_1",
          result,
          check: checkFor("int_1"),
          thumbDataUrl: null,
          showPhotoHash: null,
        },
      ],
      hidden: 0,
      repeated: 0,
    },
    answerFor([result]),
    { onOpen: () => {} },
  );
  return host;
}

async function shopHost(): Promise<HTMLElement> {
  const storefront = {
    name: "Bob's shop",
    lang: "en",
    about: { lang: "en", text: "Cotton things" },
    images: [],
    collections: [],
    featured: [],
    shop_address: SHOP,
  };
  stubRpc({
    "exchange.shop-call": () => ({ envelope: envelopeFor(storefront) }),
    "storefront.verify": () => ({ verified: true, issuer: OWNER, payload: storefront }),
    "exchange.shop-browse": () => ({
      answer: answerFor([]),
      checks: [],
    }),
  });
  const host = document.createElement("div");
  await renderShop(host, STATE);
  return host;
}

function translationReply(texts: string[]) {
  return {
    items: texts.map((text) => ({
      text: `hi:${text}`,
      source_lang: "en",
      engine: { name: "stub", remote: false },
    })),
  };
}

describe("the offering display hook point", () => {
  it("draws no translate action when the node has no engine", () => {
    setTargetsForTest([]);
    const host = cardHost();
    expect(host.querySelector(".record-text-translate")).toBeNull();
  });

  it("sends the signed title and summary with the exact params", async () => {
    let sent: unknown;
    stubRpc({
      "translation.translate": (params) => {
        sent = params;
        return translationReply(["घ", "ब"]);
      },
    });
    const host = cardHost();
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent).toEqual({
      texts: ["Cotton kurta", "Handloom cotton."],
      target_lang: "hi",
      source_lang: "en",
    });
  });

  it("keeps the original when the engine answers unavailable", async () => {
    stubRpc({
      "translation.translate": () =>
        new RpcError(-32020, "unavailable", "Other", { kind: "unavailable" }),
    });
    const host = cardHost();
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".record-text-error")?.textContent).not.toBe(""),
    );
    expect(host.textContent).toContain("Cotton kurta");
  });

  it("draws the action label in Hindi", () => {
    const host = cardHost();
    const label = host.querySelector(".record-text-translate")?.textContent ?? "";
    expect(label).toContain("अनुवाद");
    expect(label).toBe(t("translation-translate-button", { language: "हिन्दी" }));
  });
});

describe("the storefront display hook point", () => {
  it("draws no translate action when the node has no engine", async () => {
    setTargetsForTest([]);
    const host = await shopHost();
    expect(host.querySelector(".record-text-translate")).toBeNull();
  });

  it("sends the about text with the exact params", async () => {
    let sent: unknown;
    const host = await shopHost();
    stubRpc({
      "translation.translate": (params) => {
        sent = params;
        return translationReply(["कपास"]);
      },
    });
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent).toEqual({
      texts: ["Cotton things"],
      target_lang: "hi",
      source_lang: "en",
    });
  });

  it("keeps the original when the engine answers unavailable", async () => {
    const host = await shopHost();
    stubRpc({
      "translation.translate": () =>
        new RpcError(-32020, "unavailable", "Other", { kind: "unavailable" }),
    });
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".record-text-error")?.textContent).not.toBe(""),
    );
    expect(host.textContent).toContain("Cotton things");
  });

  it("draws the action label in Hindi", async () => {
    const host = await shopHost();
    const label = host.querySelector(".record-text-translate")?.textContent ?? "";
    expect(label).toContain("अनुवाद");
  });
});

describe("the want display hook point", () => {
  const want = {
    intent_id: "int_want_1",
    lang: "en",
    title: "Rice",
    summary: "Need a bag of rice.",
    want: { description: { lang: "en", text: "Any local rice." } },
  };

  function wantHost(): HTMLElement {
    const host = document.createElement("div");
    drawWantText(host, want);
    return host;
  }

  it("draws no translate action when the node has no engine", () => {
    setTargetsForTest([]);
    const host = wantHost();
    expect(host.querySelector(".record-text-translate")).toBeNull();
  });

  it("sends the signed title, summary and description with the exact params", async () => {
    let sent: unknown;
    stubRpc({
      "translation.translate": (params) => {
        sent = params;
        return translationReply(["च", "ब", "द"]);
      },
    });
    const host = wantHost();
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent).toEqual({
      texts: ["Rice", "Need a bag of rice.", "Any local rice."],
      target_lang: "hi",
      source_lang: "en",
    });
  });

  it("keeps the original when the engine answers unavailable", async () => {
    stubRpc({
      "translation.translate": () =>
        new RpcError(-32020, "unavailable", "Other", { kind: "unavailable" }),
    });
    const host = wantHost();
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".record-text-error")?.textContent).not.toBe(""),
    );
    expect(host.textContent).toContain("Rice");
  });

  it("draws the action label in Hindi", () => {
    const host = wantHost();
    const label = host.querySelector(".record-text-translate")?.textContent ?? "";
    expect(label).toContain("अनुवाद");
    expect(label).toBe(t("translation-translate-button", { language: "हिन्दी" }));
  });
});

describe("the opinion display hook point", () => {
  function opinionHost(): HTMLElement {
    return opinionCard(opinionItem({ text: "Came on time." }), {
      title: "",
      source: "Guild",
    });
  }

  it("draws no translate action when the node has no engine", () => {
    setTargetsForTest([]);
    expect(opinionHost().querySelector(".record-text-translate")).toBeNull();
  });

  it("sends the signed words with the exact params", async () => {
    let sent: unknown;
    stubRpc({
      "translation.translate": (params) => {
        sent = params;
        return translationReply(["समय"]);
      },
    });
    opinionHost().querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    expect(sent).toEqual({ texts: ["Came on time."], target_lang: "hi", source_lang: "en" });
  });

  it("keeps the original when the engine answers unavailable", async () => {
    stubRpc({
      "translation.translate": () =>
        new RpcError(-32020, "unavailable", "Other", { kind: "unavailable" }),
    });
    const host = opinionHost();
    host.querySelector<HTMLButtonElement>(".record-text-translate")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".record-text-error")?.textContent).not.toBe(""),
    );
    expect(host.textContent).toContain("Came on time.");
  });

  it("draws the action label in Hindi", () => {
    const label = opinionHost().querySelector(".record-text-translate")?.textContent ?? "";
    expect(label).toBe(t("translation-translate-button", { language: "हिन्दी" }));
  });
});
