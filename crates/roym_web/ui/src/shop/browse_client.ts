// Reading a browse answer and keeping only what the node verified.
//
// The Hub has no copy of the browse evaluator. Its own node checks every
// result and answers one `ResultCheck` per result. This module pairs the two,
// drops what the check refuses, and reads a picture only from bytes that hash
// to the signed thumbnail.

import { base64urlToBytes, dataUrl } from "../images/codec";
import { call } from "../rpc";
import type { MembershipLabel } from "../exchanges/membership";

export type GiveEntry =
  | { kind: "currency"; methods?: string[] }
  | { kind: "eep" }
  | { kind: "goods-or-service"; categories: string[] };

export interface BrowseQuery {
  kind?: "offer" | "want";
  category?: string;
  attributes?: AttributeFilter[];
  price?: PriceFilter;
  area?: unknown;
  text?: string;
  sort?: "relevance" | "newest" | "price-asc" | "price-desc";
  page?: { size?: number; cursor?: string };
  thumbnails?: boolean;
  intent_ids?: string[];
  include_unpriced?: boolean;
  include_remote?: boolean;
  in_return?: GiveEntry[];
  categories?: string[];
}

export type AttributeFilter =
  | { op: "eq"; code: string; value: string | number | boolean }
  | { op: "in"; code: string; values: Array<string | number | boolean> }
  | { op: "range"; code: string; min?: number; max?: number };

export interface PriceFilter {
  currency: string;
  min_minor?: number;
  max_minor?: number;
}

export interface BrowseResult {
  intent_id: string;
  record_id: string;
  envelope: string;
  issued_at_secs: number;
  variant_ids?: string[];
  area_match: { kind: string };
  thumb?: { hash: string; source: "shop" | "exchange"; data?: string } | null;
}

export interface ResultCheck {
  verified: boolean;
  intent_id: string;
  issuer?: string;
  title: string;
  price?: { currency: string; amount_minor?: number } | null;
  area_match: { kind: string };
  shop_address?: string;
  can_agree_as_listed: boolean;
  matches_query: boolean;
  variant_ids?: string[];
  thumb_ok: boolean;
  membership?: MembershipLabel | null;
}

export interface Facets {
  categories: Array<{ code: string; count: number }>;
  attributes: Array<{ code: string; values: Array<{ code: string; count: number }> }>;
}

export interface BrowseAnswer {
  results: BrowseResult[];
  facets: Facets;
  memberships?: Array<{ member_did: string; issuer_did: string; evidence: unknown }>;
  next_cursor?: string | null;
  truncated: { results: boolean; facets: boolean };
  skipped_currency: { count: number; at_least: boolean };
  answered_at_secs: number;
}

export interface CheckedAnswer {
  answer: BrowseAnswer;
  checks: ResultCheck[];
}

/// One result that passed every check, with the picture the Hub may draw.
export interface ShownResult {
  intentId: string;
  result: BrowseResult;
  check: ResultCheck;
  /// A ready `data:image/jpeg` URL, only from verified bytes.
  thumbDataUrl: string | null;
  /// A hash whose bytes may be read from the shop on a tap.
  showPhotoHash: string | null;
}

export interface ShownPage {
  shown: ShownResult[];
  hidden: number;
  repeated: number;
}

export interface Expect {
  ownerDid?: string;
  shopAddress?: string;
}

/// One checked page from a shop, made by this node.
export async function shopBrowse(
  shopAddress: string,
  query: BrowseQuery,
): Promise<CheckedAnswer> {
  return call<CheckedAnswer>("exchange.shop-browse", {
    shop_address: shopAddress,
    query,
  });
}

/// One checked page from an exchange, made by this node.
export async function sourceBrowse(
  source: string,
  query: BrowseQuery,
): Promise<CheckedAnswer> {
  return call<CheckedAnswer>("exchange.browse-source", {
    source,
    query,
  });
}

/// Pairs each result with its check and keeps only the results this person can
/// trust. A shop result must also be the owner's and name the shop asked; a
/// exchange result may be any verified owner's.
export function shownResults(
  answer: BrowseAnswer,
  checks: ResultCheck[],
  expect: Expect = {},
): ShownPage {
  const shown: ShownResult[] = [];
  const seen = new Set<string>();
  let hidden = 0;
  let repeated = 0;
  answer.results.forEach((result, index) => {
    const check = checks[index];
    if (
      !check ||
      !check.verified ||
      !check.matches_query ||
      (expect.ownerDid !== undefined && check.issuer !== expect.ownerDid) ||
      (expect.shopAddress !== undefined && check.shop_address !== expect.shopAddress)
    ) {
      hidden += 1;
      return;
    }
    if (seen.has(check.intent_id)) {
      repeated += 1;
      return;
    }
    seen.add(check.intent_id);
    const thumb = result.thumb;
    let thumbDataUrl: string | null = null;
    if (check.thumb_ok && thumb?.data) {
      try {
        thumbDataUrl = dataUrl("image/jpeg", base64urlToBytes(thumb.data));
      } catch {
        thumbDataUrl = null;
      }
    }
    const showPhotoHash =
      check.thumb_ok && thumb && !thumb.data && thumb.source === "shop" && check.shop_address
        ? thumb.hash
        : null;
    shown.push({
      intentId: check.intent_id,
      result,
      check,
      thumbDataUrl,
      showPhotoHash,
    });
  });
  return { shown, hidden, repeated };
}

/// Adds a page to the ones already shown. An `intentId` that a previous page
/// already held is dropped and counted as repeated, so two pages of one
/// section never draw the same card twice.
export function mergePages(previous: ShownPage, next: ShownPage): ShownPage {
  const seen = new Set(previous.shown.map((entry) => entry.intentId));
  const shown = [...previous.shown];
  let repeated = previous.repeated + next.repeated;
  for (const entry of next.shown) {
    if (seen.has(entry.intentId)) {
      repeated += 1;
      continue;
    }
    seen.add(entry.intentId);
    shown.push(entry);
  }
  return { shown, hidden: previous.hidden + next.hidden, repeated };
}
