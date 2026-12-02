import { afterEach, describe, expect, it, vi } from "vitest";
import type { MergedHit } from "../directory/search";
import { activate } from "../i18n/i18n";
import { RpcError } from "../rpc";
import { stubRpc } from "../testing/stub-rpc";
import { fakeEngine } from "../testing/translation";
import { setTargetsForTest } from "../translation/translation";
import { renderAsListedTap } from "./as_listed_tap";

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
  lang: "en",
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
};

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
    renderAsListedTap(host, HIT, "run", async () => {});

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
    renderAsListedTap(host, HIT, "run", async () => {});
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
    renderAsListedTap(host, HIT, "run", async () => {});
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
    renderAsListedTap(host, HIT, "run", async () => {});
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
    renderAsListedTap(host, HIT, "run", async () => {});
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
    renderAsListedTap(host, HIT, "run", async () => {});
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
    renderAsListedTap(host, HIT, "run", async () => {});
    await vi.waitFor(() => expect(host.querySelector("button.as-listed-send")).not.toBeNull());
    host.querySelector<HTMLButtonElement>("button.as-listed-send")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".as-listed-send-error")?.textContent).toBe(
        "This offering cannot be agreed as listed. Ask the owner for an offer.",
      ),
    );
  });
});

describe("agree as listed on an offering with variants", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    await activate("en");
  });

  it("says Ask and sends nothing", async () => {
    stubRpc({
      "directory.run-envelope": () => ({ envelope: "{}" }),
      "intent.verify": () => ({
        verified: true,
        payload: { ...PAYLOAD, variants: [{ variant_id: "size-l" }] },
      }),
    });
    const host = document.createElement("div");
    renderAsListedTap(host, HIT, "run", async () => {});
    await vi.waitFor(() =>
      expect(host.textContent).toContain("comes in more than one kind"),
    );
    expect(host.querySelector("button.as-listed-send")).toBeNull();
  });
});
