import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { activate } from "../i18n/i18n";
import { buildSetListingParams, ListingInputError, type ListingForm } from "./editor";

function baseForm(): ListingForm {
  return {
    slug: "cotton-kurta",
    title: "Cotton kurta",
    summary: "",
    lang: "en",
    categories: ["clothing"],
    conversation_address: "did:key:zConv",
    status: "active",
    mode: "enquiry",
    booking: {
      enabled: false,
      value: { lead_time_secs: "0", cancellation_window_secs: "0", max_per_booking: "1" },
    },
    price: {
      enabled: false,
      value: { currency: "EUR", model: "fixed", amount: "", tax_included: true, fees: "" },
    },
    accepts: { currency: false, methods: [], payee: "", eep: false, goods: false, categories: [] },
    product: {
      enabled: false,
      value: { unit: "piece", pack_size: "1", condition: "new", sku: "" },
    },
    service: {
      enabled: false,
      value: { duration_secs: "3600", includes: "", excludes: "", prerequisites: "" },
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
    as_listed: {
      acceptance: "confirm-first",
      not_limited: false,
      instant_cap: "20",
      quote_valid_hours: "1",
      payment_timing: "none",
      cancellation_terms: "",
      refund_terms: "",
      dispute_path: "",
    },
    attributes: [{ code: "fabric", value: "cotton" }],
    variants: [
      {
        variant_id: "size-m",
        label: "Size M",
        amount: "12.00",
        sku: "",
        attributes: [{ code: "size", value: "m" }],
      },
      {
        variant_id: "size-l",
        label: "Size L",
        amount: "13.00",
        sku: "",
        attributes: [{ code: "size", value: "l" }],
      },
    ],
  };
}

describe("the listing params with kinds", () => {
  beforeEach(async () => {
    await activate("en");
  });

  afterEach(async () => {
    await activate("en");
  });

  it("sends the attribute values and the variants, at the lowest amount", () => {
    const params = buildSetListingParams(baseForm());
    expect(params.attributes).toEqual([{ code: "fabric", value: "cotton" }]);
    const variants = params.variants as Array<Record<string, unknown>>;
    expect(variants).toHaveLength(2);
    expect(variants[0]["variant_id"]).toBe("size-m");
    expect(variants[1]["amount_minor"]).toBe(1300);
    expect((params.price as Record<string, unknown>)["amount_minor"]).toBe(1200);
    expect((params.price as Record<string, unknown>)["currency"]).toBe("EUR");
  });

  it("refuses translations while a kind exists", () => {
    const form = baseForm();
    form.translations = [{ lang: "hi", title: "सूती कुर्ता", summary: "" }];
    expect(() => buildSetListingParams(form)).toThrow(ListingInputError);
  });

  it("refuses an offer-only price while a kind exists", () => {
    const form = baseForm();
    form.price.value.model = "quote-only";
    expect(() => buildSetListingParams(form)).toThrow(ListingInputError);
  });

  it("uses the price block's currency for the kind amounts", () => {
    const form = baseForm();
    form.price.value.currency = "JPY";
    form.variants![0].amount = "1200";
    form.variants![1].amount = "1300";
    const params = buildSetListingParams(form);
    const variants = params.variants as Array<Record<string, unknown>>;
    expect(variants[0]["amount_minor"]).toBe(1200);
    expect(variants[1]["amount_minor"]).toBe(1300);
    expect((params.price as Record<string, unknown>)["amount_minor"]).toBe(1200);
  });

  it("refuses an empty or unknown currency while a kind exists", () => {
    const empty = baseForm();
    empty.price.value.currency = "";
    expect(() => buildSetListingParams(empty)).toThrow(ListingInputError);

    const unknown = baseForm();
    unknown.price.value.currency = "ZZZ";
    expect(() => buildSetListingParams(unknown)).toThrow(ListingInputError);
  });

  it("refuses a kind attribute the listing already sets", () => {
    const form = baseForm();
    form.variants = [
      {
        variant_id: "size-m",
        label: "Size M",
        amount: "12.00",
        sku: "",
        attributes: [{ code: "fabric", value: "silk" }],
      },
    ];
    expect(() => buildSetListingParams(form)).toThrow(ListingInputError);
  });
});
