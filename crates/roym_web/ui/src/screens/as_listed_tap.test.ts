import { afterEach, describe, expect, it, vi } from "vitest";
import type { MergedHit } from "../directory/search";
import { activate } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import { fakeEngine } from "../testing/translation";
import { setTargetsForTest } from "../translation/translation";
import { formatMinor } from "../money";
import { renderAsListedTap } from "./as_listed_tap";
import { type ListingPayload, tapTerms } from "./tap_terms";

const HIT = {
  intent_id: "int_1",
  record_id: "rec_listing_1",
  issuer: "did:key:zOwner",
  title: "Hedge trimming",
  summary: "Neat hedges.",
  lang: "en",
  translations: [],
  categories: ["gardening"],
  conversation_address: "did:key:zOwnerConv",
  status: "active",
  verified: true,
  revocation_status: "unknown",
  age_secs: 10,
  sources: [],
  versions_differ: false,
  can_agree_as_listed: true,
} as unknown as MergedHit;

const PAYLOAD = {
  intent_id: "int_1",
  kind: "offer",
  title: "Hedge trimming",
  lang: "en",
  categories: ["gardening"],
  conversation_address: "did:key:zOwnerConv",
  acceptance: "confirm-first",
  price: {
    currency: "EUR",
    model: "fixed",
    amount_minor: 3500,
  },
  accepts: [{ kind: "currency", methods: ["cash"], payee: "A. Gardener" }],
  deal_terms: {
    cancellation_terms: { lang: "en", text: "Free until 24 hours before" },
    refund_terms: { lang: "en", text: "Full refund" },
    dispute_path: { lang: "en", text: "Write to us first" },
    quote_valid_secs: 3600,
    payment_timing: "after-work",
  },
} satisfies ListingPayload;

function mount(host: HTMLElement): void {
  renderAsListedTap(
    host,
    { loadEnvelope: async () => "{}", conversationAddress: HIT.conversation_address },
    async () => {},
  );
}

describe("agree as listed tap", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    setTargetsForTest([]);
    await activate("en");
  });

  it("shows every term and sends the consent with no description", async () => {
    let sent: Record<string, unknown> | undefined;
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({ verified: true, payload: PAYLOAD }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
      "enquiry.set": (params) => {
        sent = params as Record<string, unknown>;
        return {};
      },
    });
    const host = document.createElement("div");
    mount(host);

    await vi.waitFor(() => expect(host.querySelector("button.as-listed-send")).not.toBeNull());
    const copy = host.textContent ?? "";
    expect(copy).toContain("Price:");
    expect(copy).toContain("Will be paid to A. Gardener");
    expect(copy).toContain("Free until 24 hours before");
    expect(copy).toContain("Full refund");
    expect(copy).toContain("Write to us first");
    expect(copy).toContain("After the work");
    expect(copy).toContain("This consent holds for 48 hours");

    host.querySelector<HTMLButtonElement>("button.as-listed-send")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    const asListed = sent?.["as_listed"] as Record<string, unknown>;
    expect(asListed["valid_for_secs"]).toBe(48 * 3600);
    expect(asListed["viewed_lang"]).toBe("en");
    expect(asListed["viewed_via_mt"]).toBe(false);
    expect("description" in (sent ?? {})).toBe(false);
  });

  it("shows the author's translation and signs that language", async () => {
    await activate("hi");
    const translated = {
      ...PAYLOAD,
      deal_terms: {
        ...PAYLOAD.deal_terms,
        cancellation_terms: { lang: "en", text: "Free until 24 hours before", translations: [{ lang: "hi", text: "रद्द करने की शर्त" }] },
        refund_terms: { lang: "en", text: "Full refund", translations: [{ lang: "hi", text: "पूरी वापसी" }] },
        dispute_path: { lang: "en", text: "Write to us first", translations: [{ lang: "hi", text: "पहले हमें लिखें" }] },
      },
    };
    let sent: Record<string, unknown> | undefined;
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({ verified: true, payload: translated }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
      "enquiry.set": (params) => {
        sent = params as Record<string, unknown>;
        return {};
      },
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.textContent).toContain("रद्द करने की शर्त"));
    expect(host.querySelector(".as-listed-mt-warning")).toBeNull();
    host.querySelector<HTMLButtonElement>("button.as-listed-send")!.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    const asListed = sent?.["as_listed"] as Record<string, unknown>;
    expect(asListed["viewed_lang"]).toBe("hi");
    expect(asListed["viewed_via_mt"]).toBe(false);
  });

  it("shows a machine translation first, and signs it after the person confirms", async () => {
    await activate("hi");
    setTargetsForTest(["hi"]);
    let sent: Record<string, unknown> | undefined;
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({ verified: true, payload: PAYLOAD }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
      "translation.translate": fakeEngine([]),
      "enquiry.set": (params) => {
        sent = params as Record<string, unknown>;
        return {};
      },
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelector(".as-listed-mt-warning")).not.toBeNull());
    expect(host.querySelector(".as-listed-mt-box")?.firstElementChild?.className).toBe(
      "as-listed-mt-warning",
    );
    const send = host.querySelector<HTMLButtonElement>("button.as-listed-send")!;
    expect(send.disabled).toBe(true);
    host.querySelector<HTMLButtonElement>("button.as-listed-mt-confirm")!.click();
    expect(send.disabled).toBe(false);
    send.click();
    await vi.waitFor(() => expect(sent).toBeDefined());
    const asListed = sent?.["as_listed"] as Record<string, unknown>;
    expect(asListed["viewed_lang"]).toBe("hi");
    expect(asListed["viewed_via_mt"]).toBe(true);
  });

  it("shows Ask alone on an offering that books a slot", async () => {
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({
        verified: true,
        payload: { ...PAYLOAD, extension: { id: "scheduling", version: 1 } },
      }),
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.textContent).toContain("Ask first"));
    expect(host.querySelector("button.as-listed-send")).toBeNull();
  });

  it("says not complete when the offering takes no currency", async () => {
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({
        verified: true,
        payload: { ...PAYLOAD, accepts: [] },
      }),
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() =>
      expect(host.textContent).toContain("cannot be agreed as listed"),
    );
    expect(host.querySelector("button.as-listed-send")).toBeNull();
  });

  it("says not complete when the currency entry has no payee", async () => {
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({
        verified: true,
        payload: {
          ...PAYLOAD,
          accepts: [{ kind: "currency", methods: ["cash"], payee: "  " }],
        },
      }),
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() =>
      expect(host.textContent).toContain("cannot be agreed as listed"),
    );
    expect(host.querySelector("button.as-listed-send")).toBeNull();
  });

  it("shows not complete when the node refuses no-currency-accepted", async () => {
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({ verified: true, payload: PAYLOAD }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
      "enquiry.set": () =>
        new RpcError(-32602, "as-listed-not-complete: no-currency-accepted", "Other", {
          code: "as-listed-not-complete",
          reason: "no-currency-accepted",
        }),
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelector("button.as-listed-send")).not.toBeNull());
    host.querySelector<HTMLButtonElement>("button.as-listed-send")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".as-listed-send-error")?.textContent).toBe(
        "This offering cannot be agreed as listed. Ask the owner for an offer.",
      ),
    );
  });
});

const VARIANTS = {
  ...PAYLOAD,
  variants: [
    {
      variant_id: "m",
      label: { lang: "en", text: "Size M" },
      amount_minor: 1_200,
    },
    {
      variant_id: "l",
      label: { lang: "en", text: "Size L" },
      amount_minor: 1_300,
    },
  ],
};

function stubVariantOffering(payload: unknown, sent: { value?: Record<string, unknown> }): void {
  stubRpc({
    "intent.verify": () => ({ verified: true, payload }),
    "conversation.open": () => ({ conversation_id: "conv_1" }),
    "enquiry.set": (params) => {
      sent.value = params as Record<string, unknown>;
      return {};
    },
  });
}

/// A browser tick: the click moves the radio group, the change calls the panel.
function choose(radio: HTMLInputElement): void {
  radio.click();
  radio.dispatchEvent(new Event("change", { bubbles: true }));
}

describe("agree as listed on an offering with variants", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    setTargetsForTest([]);
    await activate("en");
  });

  it("needs a choice before Send and names the chosen kind", async () => {
    const sent: { value?: Record<string, unknown> } = {};
    stubVariantOffering(VARIANTS, sent);
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.textContent).toContain("Choose a kind"));

    const send = host.querySelector<HTMLButtonElement>("button.as-listed-send")!;
    expect(send.disabled).toBe(true);
    const choices = host.querySelectorAll<HTMLInputElement>("input[type=radio]");
    expect(choices).toHaveLength(2);

    choices[1]!.click();
    choices[1]!.dispatchEvent(new Event("change", { bubbles: true }));
    await vi.waitFor(() => expect(send.disabled).toBe(false));
    send.click();
    await vi.waitFor(() => expect(sent.value).toBeDefined());
    const asListed = sent.value?.["as_listed"] as Record<string, unknown>;
    expect(asListed["variant"]).toBe("l");
  });

  it("follows the choice in the price line", async () => {
    const sent: { value?: Record<string, unknown> } = {};
    stubVariantOffering(VARIANTS, sent);
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelector(".as-listed-price")).not.toBeNull());
    expect(host.querySelector(".as-listed-price")?.textContent).toContain(
      formatMinor(3_500, "EUR"),
    );
    choose(host.querySelectorAll<HTMLInputElement>("input[type=radio]")[0]!);
    await vi.waitFor(() =>
      expect(host.querySelector(".as-listed-price")?.textContent).toContain(
        formatMinor(1_200, "EUR"),
      ),
    );
  });

  it("shows an English label to a Hindi reader with a note that it is original", async () => {
    await activate("hi");
    const sent: { value?: Record<string, unknown> } = {};
    stubVariantOffering(VARIANTS, sent);
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelectorAll("input[type=radio]")).toHaveLength(2));
    expect(host.querySelector(".as-listed-variant-label")?.textContent).toContain("Size M");
    host.querySelectorAll<HTMLInputElement>("input[type=radio]")[0]!.click();
    host.querySelectorAll<HTMLInputElement>("input[type=radio]")[0]!.dispatchEvent(
      new Event("change", { bubbles: true }),
    );
    await vi.waitFor(() => expect(host.querySelector(".as-listed-scope")).not.toBeNull());
    const scope = host.querySelector(".as-listed-scope")?.textContent ?? "";
    expect(scope).toContain("Size M");
    expect(host.querySelector(".as-listed-scope-note")).not.toBeNull();
  });

  it("shows an authored Hindi label in Hindi and does not call it original", async () => {
    await activate("hi");
    const hindi = {
      ...VARIANTS,
      translations: [{ lang: "hi", title: "घेज ट्रिमिंग" }],
      variants: [
        {
          variant_id: "m",
          label: {
            lang: "en",
            text: "Size M",
            translations: [{ lang: "hi", text: "आकार एम" }],
          },
          amount_minor: 1_200,
        },
      ],
    };
    const sent: { value?: Record<string, unknown> } = {};
    stubVariantOffering(hindi, sent);
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelectorAll("input[type=radio]")).toHaveLength(1));
    expect(host.querySelector(".as-listed-variant-label")?.textContent).toContain("आकार एम");
    host.querySelector<HTMLInputElement>("input[type=radio]")!.click();
    host.querySelector<HTMLInputElement>("input[type=radio]")!.dispatchEvent(
      new Event("change", { bubbles: true }),
    );
    await vi.waitFor(() =>
      expect(host.querySelector(".as-listed-scope")?.textContent).toContain("आकार एम"),
    );
    expect(host.querySelector(".as-listed-scope-note")).toBeNull();
  });

  it("choosing a second kind clears the first", async () => {
    const sent: { value?: Record<string, unknown> } = {};
    stubVariantOffering(VARIANTS, sent);
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelectorAll("input[type=radio]")).toHaveLength(2));
    const choices = host.querySelectorAll<HTMLInputElement>("input[type=radio]");
    choose(choices[0]!);
    choose(choices[1]!);
    expect(choices[0]!.checked).toBe(false);
    expect(choices[1]!.checked).toBe(true);
    host.querySelector<HTMLButtonElement>("button.as-listed-send")!.click();
    await vi.waitFor(() => expect(sent.value).toBeDefined());
    expect((sent.value?.["as_listed"] as Record<string, unknown>)["variant"]).toBe("l");
  });

  it("confirming the machine text before choosing a kind allows send", async () => {
    await activate("hi");
    setTargetsForTest(["hi"]);
    const sent: { value?: Record<string, unknown> } = {};
    stubRpc({
      "intent.verify": () => ({ verified: true, payload: VARIANTS }),
      "conversation.open": () => ({ conversation_id: "conv_1" }),
      "translation.translate": fakeEngine([]),
      "enquiry.set": (params) => {
        sent.value = params as Record<string, unknown>;
        return {};
      },
    });
    const host = document.createElement("div");
    mount(host);
    await vi.waitFor(() => expect(host.querySelector(".as-listed-mt-warning")).not.toBeNull());
    const send = host.querySelector<HTMLButtonElement>("button.as-listed-send")!;
    expect(send.disabled).toBe(true);
    host.querySelector<HTMLButtonElement>("button.as-listed-mt-confirm")!.click();
    expect(send.disabled).toBe(true);
    choose(host.querySelectorAll<HTMLInputElement>("input[type=radio]")[0]!);
    expect(send.disabled).toBe(false);
  });
});

describe("the tap terms of a verified offering", () => {
  it("accepts a fixed amount, deal terms and a payee", () => {
    const terms = tapTerms(PAYLOAD);
    expect(terms).not.toBeNull();
    expect(terms?.payee).toBe("A. Gardener");
    expect(terms?.price.amount_minor).toBe(3_500);
  });

  it("refuses a missing payee, a non-fixed price and missing deal terms", () => {
    expect(tapTerms({ ...PAYLOAD, accepts: [] })).toBeNull();
    expect(
      tapTerms({ ...PAYLOAD, price: { ...PAYLOAD.price, model: "per-hour" } }),
    ).toBeNull();
    expect(tapTerms({ ...PAYLOAD, deal_terms: null })).toBeNull();
  });
});
