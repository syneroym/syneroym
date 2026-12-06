// The terms the "Agree as listed" panel reads from a verified offering, and
// the language rule for one line of a signed text.

import { sameLanguage } from "../i18n/text_lang";

export interface LocalText {
  lang: string;
  text: string;
  translations?: Array<{ lang: string; text: string }>;
}

export interface ListingPrice {
  currency: string;
  model: string;
  amount_minor?: number;
}

export interface ListingDealTerms {
  cancellation_terms: LocalText;
  refund_terms: LocalText;
  dispute_path: LocalText;
  quote_valid_secs: number;
  payment_timing?: "before-work" | "after-work" | null;
}

export interface ListingVariant {
  variant_id: string;
  label: LocalText;
  attributes?: unknown[];
  amount_minor: number;
}

export interface ListingPayload {
  intent_id: string;
  kind?: "offer" | "want";
  title: string;
  lang: string;
  translations?: Array<{ lang: string; title?: string; summary?: string }>;
  categories: string[];
  conversation_address: string;
  extension?: { id: string; version: number } | null;
  acceptance?: "instant" | "confirm-first";
  price?: ListingPrice | null;
  accepts?: Array<{
    kind?: string;
    methods?: string[];
    payee?: string;
  }>;
  deal_terms?: ListingDealTerms | null;
  variants?: ListingVariant[];
}

/// The part of a verified offering the panel needs to draw the terms. A null
/// answer means the offering cannot be agreed as listed: no fixed amount, no
/// deal terms, or no payee.
export interface TapTerms {
  price: ListingPrice & { amount_minor: number };
  terms: ListingDealTerms;
  payee: string;
}

export function tapTerms(payload: ListingPayload): TapTerms | null {
  const price = payload.price;
  const terms = payload.deal_terms;
  const currencyEntry = Array.isArray(payload.accepts)
    ? payload.accepts.find((entry) => entry.kind === "currency")
    : undefined;
  const payee = currencyEntry?.payee?.trim() ?? "";
  if (
    !price ||
    price.model !== "fixed" ||
    price.amount_minor === undefined ||
    !terms ||
    !payee
  ) {
    return null;
  }
  return {
    price: { ...price, amount_minor: price.amount_minor },
    terms,
    payee,
  };
}

/// One signed line in the reader's language when the author wrote a
/// translation for it; otherwise the original, marked as not authored.
export interface ShownLine {
  text: string;
  authored: boolean;
  lang: string;
}

export function shownLine(field: LocalText | undefined, readerLang: string): ShownLine | null {
  if (!field) return null;
  if (sameLanguage(field.lang, readerLang)) {
    return { text: field.text, authored: true, lang: field.lang };
  }
  const translated = field.translations?.find((tr) => sameLanguage(tr.lang, readerLang));
  if (translated) {
    return { text: translated.text, authored: true, lang: readerLang };
  }
  return { text: field.text, authored: false, lang: field.lang };
}

/// The offering title as one signed line, in the reader's language when the
/// author translated it.
export function shownTitle(payload: ListingPayload, readerLang: string): ShownLine {
  return (
    shownLine(
      {
        lang: payload.lang,
        text: payload.title,
        translations: (payload.translations ?? []).flatMap((tr) =>
          tr.title === undefined ? [] : [{ lang: tr.lang, text: tr.title }],
        ),
      },
      readerLang,
    ) ?? { text: payload.title, authored: false, lang: payload.lang }
  );
}
