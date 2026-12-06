import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { renderListings } from "../screens/listings";
import { buildSetListingParams, type ListingForm } from "./editor";

function formWithTranslations(): ListingForm {
  return {
    slug: "cotton-kurta",
    title: "Cotton kurta",
    summary: "",
    lang: "en",
    translations: [
      {
        lang: "hi",
        title: "सूती कुर्ता",
        summary: "",
        includes: ["फीता"],
        excludes: ["धुलाई"],
        prerequisites: ["पैमाइश"],
      },
    ],
    categories: ["clothing"],
    conversation_address: "did:key:zConv",
    status: "active",
    mode: "enquiry",
    booking: {
      enabled: false,
      value: { lead_time_secs: "0", cancellation_window_secs: "0", max_per_booking: "1" },
    },
    price: {
      enabled: true,
      value: { currency: "INR", model: "fixed", amount: "1200", tax_included: true, fees: "" },
    },
    accepts: {
      currency: true,
      methods: ["cash"],
      payee: "Ravi",
      eep: false,
      goods: false,
      categories: [],
    },
    product: {
      enabled: true,
      value: { unit: "piece", pack_size: "1", condition: "new", sku: "" },
    },
    service: {
      enabled: true,
      value: {
        duration_secs: "3600",
        includes: "hemming",
        excludes: "wash",
        prerequisites: "measure",
      },
    },
    location: {
      enabled: false,
      value: { where: "remote", address_disclosure: "on-agreement", area_label: "" },
    },
    relationship: { enabled: false, value: { open_to: "anyone", member_of: "" } },
    service_record: {
      enabled: false,
      value: { issues_fulfilment_receipt: false, warranty_secs: "0", retention_secs: "0" },
    },
    attributes: [],
    variants: [
      {
        variant_id: "size-m",
        label: "Size M",
        amount: "1200",
        sku: "",
        attributes: [],
        label_translations: [{ lang: "hi", label: "आकार M" }],
      },
    ],
    links: [],
    as_listed: {
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: "20",
      quote_valid_hours: "1",
      payment_timing: "none",
      cancellation_terms: "Free until a day before",
      refund_terms: "Full refund",
      dispute_path: "Write first",
      deal_text_translations: [
        {
          lang: "hi",
          cancellation_terms: "एक दिन पहले तक मुफ्त",
          refund_terms: "पूरी वापसी",
          dispute_path: "पहले लिखें",
        },
      ],
    },
  };
}

describe("the translation rows", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("sends each deal text, service item and kind label in the translation language", () => {
    const params = buildSetListingParams(formWithTranslations());
    const terms = params.deal_terms as Record<string, { translations?: unknown }>;
    expect(terms.cancellation_terms.translations).toEqual([
      { lang: "hi", text: "एक दिन पहले तक मुफ्त" },
    ]);
    expect(terms.refund_terms.translations).toEqual([{ lang: "hi", text: "पूरी वापसी" }]);
    expect(terms.dispute_path.translations).toEqual([{ lang: "hi", text: "पहले लिखें" }]);
    const translations = params.translations as Array<Record<string, unknown>>;
    expect(translations[0].includes).toEqual(["फीता"]);
    expect(translations[0].excludes).toEqual(["धुलाई"]);
    expect(translations[0].prerequisites).toEqual(["पैमाइश"]);
    const variants = params.variants as Array<{ label: { translations?: unknown } }>;
    expect(variants[0].label.translations).toEqual([{ lang: "hi", text: "आकार M" }]);
  });

  it("draws a deal text and service item row for a new language", async () => {
    stubRpc({ "storefront.get": () => null, "intent.list": () => ({ intents: [] }) });
    const host = document.createElement("div");
    await renderListings(host);
    host.querySelector<HTMLInputElement>(".listing-service-includes")!.value = "hemming";
    host.querySelector<HTMLInputElement>(".listing-service-excludes")!.value = "wash";
    host.querySelector<HTMLInputElement>(".listing-service-prerequisites")!.value = "measure";
    const service = host.querySelector<HTMLInputElement>(".block-service .block-enabled")!;
    service.checked = true;
    service.dispatchEvent(new Event("change"));
    host.querySelector<HTMLButtonElement>(".listing-translation-add-btn")!.click();

    expect(host.querySelector(".listing-deal-cancellation-hi")).not.toBeNull();
    expect(host.querySelectorAll(".listing-service-translation-includes-0")).toHaveLength(1);
    expect(host.querySelectorAll(".listing-service-translation-excludes-0")).toHaveLength(1);
    expect(host.querySelectorAll(".listing-service-translation-prerequisites-0")).toHaveLength(1);

    host.querySelector<HTMLButtonElement>(".listing-variant-add-btn")!.click();
    expect(host.querySelector(".listing-variant-label-hi")).not.toBeNull();
  });

  it("sends no service translation when the service block is off", async () => {
    let saved: Record<string, unknown> | undefined;
    stubRpc({
      "storefront.get": () => null,
      "intent.list": () => ({ intents: [] }),
      "intent.set": (params) => {
        saved = params;
        return { intent_id: "l1", record_id: "r1", version_count: 1 };
      },
    });
    const host = document.createElement("div");
    await renderListings(host);
    host.querySelector<HTMLInputElement>(".listing-title-input")!.value = "Cotton kurta";
    host.querySelector<HTMLInputElement>(".listing-slug-input")!.value = "cotton-kurta";
    host.querySelector<HTMLInputElement>(".listing-service-includes")!.value = "hemming";
    const enabled = host.querySelector<HTMLInputElement>(".block-service .block-enabled")!;
    enabled.checked = true;
    enabled.dispatchEvent(new Event("change"));
    host.querySelector<HTMLButtonElement>(".listing-translation-add-btn")!.click();
    host.querySelector<HTMLInputElement>(".listing-translation-title")!.value = "सूती कुर्ता";
    host.querySelector<HTMLInputElement>(".listing-service-translation-includes-0")!.value = "फीता";

    enabled.checked = false;
    enabled.dispatchEvent(new Event("change"));

    host.querySelector<HTMLButtonElement>(".save-listing")!.click();
    await vi.waitFor(() => expect(saved).toBeDefined());
    expect(saved!.service).toBeUndefined();
    const translations = saved!.translations as Array<Record<string, unknown>>;
    expect(translations[0].includes).toBeUndefined();
  });
});
