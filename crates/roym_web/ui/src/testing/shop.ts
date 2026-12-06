// Small signed-looking fixtures for the shop tests. Only the fields a screen
// reads are present; the node's verifier is stubbed in each test.

import type { BrowseAnswer, BrowseQuery, BrowseResult, ResultCheck } from "../shop/browse_client";

export function envelopeFor(payload: object): string {
  return JSON.stringify({ payload });
}

export function offerPayload(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    intent_id: "int_kurta",
    kind: "offer",
    title: "Cotton kurta",
    summary: "Handloom cotton.",
    lang: "en",
    status: "active",
    translations: [],
    categories: ["clothing"],
    conversation_address: "did:key:zOwnerConv",
    price: { currency: "INR", model: "fixed", amount_minor: 120_000, tax_included: true },
    accepts: [{ kind: "currency", methods: ["cash"], payee: "Ravi" }],
    deal_terms: {
      cancellation_terms: { lang: "en", text: "Free until a day before" },
      refund_terms: { lang: "en", text: "Full refund" },
      dispute_path: { lang: "en", text: "Write first" },
      quote_valid_secs: 3_600,
    },
    images: [],
    attributes: [{ code: "fabric", value: "cotton" }],
    variants: [],
    links: [],
    product: { unit: "piece" },
    ...overrides,
  };
}

export function resultFor(
  id: string,
  overrides: Partial<BrowseResult> = {},
): BrowseResult {
  return {
    intent_id: id,
    record_id: `rec_${id}`,
    envelope: envelopeFor(offerPayload({ intent_id: id })),
    issued_at_secs: 1_000,
    variant_ids: [],
    area_match: { kind: "not-queried" },
    thumb: null,
    ...overrides,
  };
}

export function checkFor(
  id: string,
  overrides: Partial<ResultCheck> = {},
): ResultCheck {
  return {
    verified: true,
    intent_id: id,
    issuer: "did:key:zOwner",
    title: "Cotton kurta",
    price: { currency: "INR", amount_minor: 120_000 },
    area_match: { kind: "not-queried" },
    shop_address: "did:key:zShop",
    can_agree_as_listed: true,
    matches_query: true,
    variant_ids: [],
    thumb_ok: true,
    ...overrides,
  };
}

export function answerFor(
  results: BrowseResult[],
  overrides: Partial<BrowseAnswer> = {},
): BrowseAnswer {
  return {
    results,
    facets: { categories: [], attributes: [] },
    truncated: { results: false, facets: false },
    skipped_currency: { count: 0, at_least: false },
    answered_at_secs: 1_000,
    ...overrides,
  };
}

export const DEFAULT_QUERY: BrowseQuery = {
  thumbnails: true,
  page: { size: 20 },
};
