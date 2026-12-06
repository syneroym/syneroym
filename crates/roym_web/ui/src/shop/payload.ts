// Reading display fields from an envelope the node already verified. Nothing
// here trusts an answer's own fields; every value comes from the signed
// payload.

import type { ListingPayload } from "../screens/tap_terms";

export interface PayloadImage {
  hash: string;
  media_type: string;
  width: number;
  height: number;
  bytes: number;
  thumb_hash: string;
  alt: string;
  lang?: string | null;
}

export interface PayloadAttribute {
  code: string;
  value: string | number | boolean;
}

export interface PayloadLink {
  relation: string;
  link: string;
  shop_address?: string;
}

export interface Payload extends ListingPayload {
  summary: string;
  status: string;
  images: PayloadImage[];
  attributes: PayloadAttribute[];
  variants: Array<{
    variant_id: string;
    label: { lang: string; text: string; translations?: Array<{ lang: string; text: string }> };
    attributes: PayloadAttribute[];
    amount_minor: number;
  }>;
  links: PayloadLink[];
  product?: { unit: string } | null;
  service?: { duration_secs?: number } | null;
}

/// The signed payload of an envelope string, or null when it does not parse.
export function readPayload(envelope: string): Payload | null {
  try {
    const parsed = JSON.parse(envelope) as { payload?: unknown };
    const payload = parsed?.payload;
    if (typeof payload !== "object" || payload === null) return null;
    const signed = payload as Partial<Payload>;
    // An empty list is left out of the signed payload, so every list gets its
    // empty value here.
    return {
      ...(signed as Payload),
      images: signed.images ?? [],
      attributes: signed.attributes ?? [],
      variants: signed.variants ?? [],
      links: signed.links ?? [],
    };
  } catch {
    return null;
  }
}

export type PriceView =
  | { kind: "amount"; amountMinor: number; currency: string; from: boolean }
  | { kind: "model"; model: string };

/// What a card or an offering page shows for a price. A variant offering
/// shows the lowest matching variant, and "from" only when more than one
/// variant matches.
export function offeringPrice(
  payload: Payload,
  variantIds: string[] = [],
): PriceView | null {
  const price = payload.price;
  if (!price) return null;
  if (price.model !== "fixed" || price.amount_minor === undefined) {
    if (price.model === "fixed") return null;
    return { kind: "model", model: price.model };
  }
  const variants = payload.variants ?? [];
  if (variants.length === 0) {
    return {
      kind: "amount",
      amountMinor: price.amount_minor,
      currency: price.currency,
      from: false,
    };
  }
  const matching =
    variantIds.length > 0
      ? variants.filter((variant) => variantIds.includes(variant.variant_id))
      : variants;
  const amounts = matching.map((variant) => variant.amount_minor);
  if (amounts.length === 0) {
    return {
      kind: "amount",
      amountMinor: price.amount_minor,
      currency: price.currency,
      from: true,
    };
  }
  return {
    kind: "amount",
    amountMinor: Math.min(...amounts),
    currency: price.currency,
    from: amounts.length > 1,
  };
}
