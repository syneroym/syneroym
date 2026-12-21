// Turning a saved offering into the listing form, so an edit keeps the ids,
// links and translations a deal may name.

import { minorToDecimal, currencyMinorExponent } from "../money";
import { t } from "../i18n/i18n";
import { ONE_SHOT_REF, SCHEDULING_REF, type ExtensionRef } from "../extensions/registry";
import { call } from "../rpc";
import type {
  AsListedFields,
  DealTextTranslation,
  ListingForm,
  ListingFormImage,
  ListingTranslation,
} from "./editor";
import type { LinkRow } from "./links_section";
import type { VariantFormRow } from "./variants";

interface TextTranslationView {
  lang: string;
  text: string;
}

interface LocalTextView {
  lang?: string;
  text?: string;
  translations?: TextTranslationView[];
}

interface AcceptView {
  kind: string;
  methods?: string[];
  payee?: string;
  categories?: string[];
}

interface VariantView {
  variant_id?: string;
  label?: LocalTextView;
  attributes?: Array<{ code: string; value: string | number | boolean }>;
  amount_minor?: number;
  sku?: string;
}

interface LinkView {
  relation?: string;
  link?: string;
  shop_address?: string;
}

interface PayloadView {
  slug?: string;
  title?: string;
  summary?: string;
  lang?: string;
  translations?: Array<{
    lang?: string;
    title?: string;
    summary?: string;
    includes?: string[];
    excludes?: string[];
    prerequisites?: string[];
  }>;
  categories?: string[];
  conversation_address?: string;
  shop_address?: string;
  status?: string;
  extension?: ExtensionRef;
  booking?: {
    lead_time_secs?: number;
    cancellation_window_secs?: number;
    max_per_booking?: number;
  };
  price?: {
    currency?: string;
    model?: string;
    amount_minor?: number;
    tax_included?: boolean;
    fees_minor?: number;
  };
  accepts?: AcceptView[];
  product?: { unit?: string; pack_size?: number; condition?: string; sku?: string };
  service?: { duration_secs?: number; includes?: string[]; excludes?: string[]; prerequisites?: string[] };
  location?: {
    where?: string;
    address_disclosure?: string;
    service_area?: Array<{ kind?: string; label?: string }>;
  };
  relationship?: { open_to?: string; member_of?: string };
  service_record?: {
    issues_fulfilment_receipt?: boolean;
    warranty_secs?: number;
    retention_secs?: number;
  };
  acceptance?: string;
  not_limited?: boolean;
  instant_cap?: number;
  deal_terms?: {
    cancellation_terms?: LocalTextView;
    refund_terms?: LocalTextView;
    dispute_path?: LocalTextView;
    quote_valid_secs?: number;
    payment_timing?: string;
  };
  images?: ListingFormImage[];
  attributes?: Array<{ code: string; value: string | number | boolean }>;
  variants?: VariantView[];
  links?: LinkView[];
  inbox_address?: string;
}

function localText(value: LocalTextView | undefined): string {
  return typeof value?.text === "string" ? value.text : "";
}

function translatedText(value: LocalTextView | undefined, lang: string): string {
  if (value?.lang === lang) return value.text ?? "";
  return value?.translations?.find((translation) => translation.lang === lang)?.text ?? "";
}

function listTokens(items: string[] | undefined): string {
  return (items ?? []).join(", ");
}

function variantAmount(value: VariantView, exponent: number): string {
  return typeof value.amount_minor === "number"
    ? minorToDecimal(value.amount_minor, exponent)
    : "";
}

function modeOf(extension: ExtensionRef | undefined): ListingForm["mode"] {
  if (extension?.id === SCHEDULING_REF.id) return "slots";
  if (extension?.id === ONE_SHOT_REF.id) return "order";
  return "enquiry";
}

function acceptsOf(payload: PayloadView) {
  const currency = payload.accepts?.find((entry) => entry.kind === "currency");
  const goods = payload.accepts?.find((entry) => entry.kind === "goods-or-service");
  return {
    currency: currency !== undefined,
    methods: currency?.methods ?? [],
    payee: currency?.payee ?? "",
    eep: payload.accepts?.some((entry) => entry.kind === "eep") ?? false,
    goods: goods !== undefined,
    categories: goods?.categories ?? [],
  };
}

function translationsOf(payload: PayloadView): ListingTranslation[] {
  return (payload.translations ?? []).map((translation) => ({
    lang: translation.lang ?? "",
    title: translation.title ?? "",
    summary: translation.summary ?? "",
    ...(translation.includes !== undefined ? { includes: translation.includes } : {}),
    ...(translation.excludes !== undefined ? { excludes: translation.excludes } : {}),
    ...(translation.prerequisites !== undefined
      ? { prerequisites: translation.prerequisites }
      : {}),
  }));
}

function dealTranslationsOf(
  payload: PayloadView,
  languages: readonly string[],
): DealTextTranslation[] {
  const terms = payload.deal_terms;
  return languages.map((lang) => ({
    lang,
    cancellation_terms: translatedText(terms?.cancellation_terms, lang),
    refund_terms: translatedText(terms?.refund_terms, lang),
    dispute_path: translatedText(terms?.dispute_path, lang),
  }));
}

function asListedOf(payload: PayloadView, languages: readonly string[]): AsListedFields {
  const terms = payload.deal_terms;
  const seconds = terms?.quote_valid_secs ?? 3_600;
  return {
    acceptance: payload.acceptance === "instant" ? "instant" : "confirm-first",
    not_limited: payload.not_limited ?? false,
    instant_cap: String(payload.instant_cap ?? 20),
    quote_valid_hours: String(Math.max(1, Math.round(seconds / 3_600))),
    payment_timing:
      terms?.payment_timing === "before-work" || terms?.payment_timing === "after-work"
        ? terms.payment_timing
        : "none",
    cancellation_terms: localText(terms?.cancellation_terms),
    refund_terms: localText(terms?.refund_terms),
    dispute_path: localText(terms?.dispute_path),
    deal_text_translations: dealTranslationsOf(payload, languages),
  };
}

function variantsOf(payload: PayloadView): VariantFormRow[] {
  const exponent = currencyMinorExponent(payload.price?.currency ?? "") ?? 2;
  return (payload.variants ?? []).map((variant) => {
    const labelTranslations = (variant.label?.translations ?? []).map((translation) => ({
      lang: translation.lang,
      label: translation.text,
    }));
    return {
      variant_id: variant.variant_id ?? "",
      label: localText(variant.label),
      amount: variantAmount(variant, exponent),
      sku: variant.sku ?? "",
      attributes: variant.attributes ?? [],
      ...(labelTranslations.length > 0 ? { label_translations: labelTranslations } : {}),
    };
  });
}

function linksOf(payload: PayloadView): LinkRow[] {
  return (payload.links ?? [])
    .filter((link): link is LinkView & { link: string } => typeof link.link === "string")
    .map((link) => ({
      relation: link.relation ?? "related",
      link: link.link,
      ...(link.shop_address !== undefined ? { shop_address: link.shop_address } : {}),
    }));
}

/// The listing form for one saved payload. Every field the editor can change
/// is filled, so an unchanged load and save signs the same values.
export function listingFormFromPayload(payload: unknown): ListingForm | null {
  if (typeof payload !== "object" || payload === null) return null;
  const view = payload as PayloadView;
  const languages = translationsOf(view).map((translation) => translation.lang);
  const exponent = currencyMinorExponent(view.price?.currency ?? "") ?? 2;
  const area = view.location?.service_area?.find((entry) => entry.kind === "named");
  return {
    slug: view.slug ?? "",
    title: view.title ?? "",
    summary: view.summary ?? "",
    lang: view.lang,
    translations: translationsOf(view),
    categories: view.categories ?? [],
    conversation_address: view.conversation_address ?? "",
    shop_address: view.shop_address,
    images: (view.images ?? []).map((image) => ({ ...image, alt: image.alt ?? "" })),
    status:
      view.status === "draft" || view.status === "withdrawn" ? view.status : "active",
    mode: modeOf(view.extension),
    booking: {
      enabled: view.booking !== undefined,
      value: {
        lead_time_secs: String(view.booking?.lead_time_secs ?? 0),
        cancellation_window_secs: String(view.booking?.cancellation_window_secs ?? 0),
        max_per_booking: String(view.booking?.max_per_booking ?? 1),
      },
    },
    price: {
      enabled: view.price !== undefined,
      value: {
        currency: view.price?.currency ?? "",
        model:
          view.price?.model === "per-hour" ||
          view.price?.model === "per-unit" ||
          view.price?.model === "quote-only"
            ? view.price.model
            : "fixed",
        amount:
          typeof view.price?.amount_minor === "number"
            ? minorToDecimal(view.price.amount_minor, exponent)
            : "",
        tax_included: view.price?.tax_included ?? false,
        fees:
          typeof view.price?.fees_minor === "number"
            ? minorToDecimal(view.price.fees_minor, exponent)
            : "",
      },
    },
    accepts: acceptsOf(view),
    product: {
      enabled: view.product !== undefined,
      value: {
        unit: view.product?.unit ?? "piece",
        pack_size: String(view.product?.pack_size ?? 1),
        condition:
          view.product?.condition === "used" || view.product?.condition === "refurbished"
            ? view.product.condition
            : "new",
        sku: view.product?.sku ?? "",
      },
    },
    service: {
      enabled: view.service !== undefined,
      value: {
        duration_secs: String(view.service?.duration_secs ?? 3600),
        includes: listTokens(view.service?.includes),
        excludes: listTokens(view.service?.excludes),
        prerequisites: listTokens(view.service?.prerequisites),
      },
    },
    location: {
      enabled: view.location !== undefined,
      value: {
        where:
          view.location?.where === "at-giver" || view.location?.where === "at-receiver"
            ? view.location.where
            : "remote",
        address_disclosure:
          view.location?.address_disclosure === "public" ? "public" : "on-agreement",
        area_label: area?.label ?? "",
      },
    },
    relationship: {
      enabled: view.relationship !== undefined,
      value: {
        open_to:
          view.relationship?.open_to === "members" ||
          view.relationship?.open_to === "referral" ||
          view.relationship?.open_to === "past-counterparties"
            ? view.relationship.open_to
            : "anyone",
        member_of: view.relationship?.member_of ?? "",
      },
    },
    service_record: {
      enabled: view.service_record !== undefined,
      value: {
        issues_fulfilment_receipt: view.service_record?.issues_fulfilment_receipt ?? false,
        warranty_secs: String(view.service_record?.warranty_secs ?? 0),
        retention_secs: String(view.service_record?.retention_secs ?? 0),
      },
    },
    attributes: view.attributes ?? [],
    variants: variantsOf(view),
    links: linksOf(view),
    notify: typeof view.inbox_address === "string" && view.inbox_address.length > 0,
    as_listed: asListedOf(view, languages),
  };
}

/// Reads one of the owner's saved offerings and builds its form.
export async function loadSavedOffering(intentId: string): Promise<ListingForm> {
  const answer = await call<{ envelope?: string } | null>("intent.get", {
    intent_id: intentId,
  });
  if (!answer?.envelope) throw new Error(t("listing-edit-missing"));
  const envelope = JSON.parse(answer.envelope) as { payload?: unknown };
  const form = listingFormFromPayload(envelope.payload);
  if (form === null) throw new Error(t("listing-edit-unreadable"));
  return form;
}
