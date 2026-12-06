import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { buildSetListingParams, type ListingForm } from "./editor";
import { listingFormFromPayload, loadSavedOffering } from "./load";

function fullForm(): ListingForm {
  return {
    slug: "cotton-kurta",
    title: "Cotton kurta",
    summary: "Handloom cotton.",
    lang: "en",
    translations: [
      {
        lang: "hi",
        title: "सूती कुर्ता",
        summary: "हथकरघे का सूती।",
        includes: ["फीता"],
        excludes: ["धुलाई"],
        prerequisites: ["पैमाइश"],
      },
    ],
    categories: ["clothing"],
    conversation_address: "did:key:zConv",
    shop_address: "did:key:zShop",
    images: [
      {
        hash: "a".repeat(64),
        media_type: "image/jpeg",
        width: 2,
        height: 2,
        bytes: 4,
        thumb_hash: "b".repeat(64),
        alt: "Kurta",
        lang: "en",
      },
    ],
    status: "active",
    mode: "enquiry",
    booking: {
      enabled: true,
      value: { lead_time_secs: "60", cancellation_window_secs: "0", max_per_booking: "1" },
    },
    price: {
      enabled: true,
      value: { currency: "INR", model: "fixed", amount: "1200", tax_included: true, fees: "0" },
    },
    accepts: {
      currency: true,
      methods: ["cash"],
      payee: "Ravi",
      eep: true,
      goods: true,
      categories: ["clothing"],
    },
    product: {
      enabled: true,
      value: { unit: "piece", pack_size: "1", condition: "new", sku: "K-1" },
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
      enabled: true,
      value: { where: "remote", address_disclosure: "on-agreement", area_label: "Jaipur" },
    },
    relationship: { enabled: true, value: { open_to: "anyone", member_of: "" } },
    service_record: {
      enabled: true,
      value: { issues_fulfilment_receipt: true, warranty_secs: "0", retention_secs: "86400" },
    },
    attributes: [{ code: "fabric", value: "cotton" }],
    variants: [
      {
        variant_id: "size-m",
        label: "Size M",
        amount: "1200",
        sku: "K-M",
        attributes: [{ code: "size", value: "m" }],
        label_translations: [{ lang: "hi", label: "आकार M" }],
      },
      {
        variant_id: "size-l",
        label: "Size L",
        amount: "1300",
        sku: "",
        attributes: [{ code: "size", value: "l" }],
        label_translations: [{ lang: "hi", label: "आकार L" }],
      },
    ],
    links: [
      {
        relation: "related",
        link: "roym:did:key:zOther/intent/int_target",
        shop_address: "did:key:zOtherShop",
      },
    ],
    as_listed: {
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: "3",
      quote_valid_hours: "1",
      payment_timing: "after-work",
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

function payloadOf(params: Record<string, unknown>): Record<string, unknown> {
  return { intent_id: "int_kurta", kind: "offer", ...params };
}

describe("loading a saved offering", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("an unchanged load and save signs the same values", () => {
    const params = buildSetListingParams(fullForm());
    const again = buildSetListingParams(listingFormFromPayload(payloadOf(params))!);
    expect(again).toEqual(params);
  });

  it("fills a picture with no description as empty text", () => {
    const params = buildSetListingParams(fullForm());
    const images = params.images as Array<Record<string, unknown>>;
    delete images[0].alt;
    delete images[0].lang;
    const form = listingFormFromPayload(payloadOf(params))!;
    expect(form.images?.[0].alt).toBe("");
    const again = buildSetListingParams(form).images as Array<Record<string, unknown>>;
    expect(again[0].alt).toBe("");
    expect(again[0].lang).toBeUndefined();
  });

  it("an edit keeps the variant ids", () => {
    const form = listingFormFromPayload(payloadOf(buildSetListingParams(fullForm())))!;
    form.variants![0].label = "Size Medium";
    const params = buildSetListingParams(form);
    const variants = params.variants as Array<Record<string, unknown>>;
    expect(variants.map((variant) => variant.variant_id)).toEqual(["size-m", "size-l"]);
  });

  it("an edit keeps the links, with the hint", () => {
    const form = listingFormFromPayload(payloadOf(buildSetListingParams(fullForm())))!;
    expect(form.links).toEqual([
      {
        relation: "related",
        link: "roym:did:key:zOther/intent/int_target",
        shop_address: "did:key:zOtherShop",
      },
    ]);
    const params = buildSetListingParams(form);
    expect(params.links).toEqual(form.links);
  });

  it("editing a loaded variant label keeps its id", () => {
    const form = listingFormFromPayload(payloadOf(buildSetListingParams(fullForm())))!;
    form.variants![0].label = "Size Medium";
    const variants = buildSetListingParams(form).variants as Array<Record<string, unknown>>;
    expect(variants[0].variant_id).toBe("size-m");
  });

  it("reads the offering named by intent.get", async () => {
    const params = buildSetListingParams(fullForm());
    stubRpc({
      "intent.get": () => ({ envelope: JSON.stringify({ payload: payloadOf(params) }) }),
    });
    const form = await loadSavedOffering("int_kurta");
    expect(form.title).toBe("Cotton kurta");
    expect(form.variants?.map((variant) => variant.variant_id)).toEqual(["size-m", "size-l"]);
  });
});
