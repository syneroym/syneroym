// Pure mapping for the "Kinds and sizes" table: the variant id a new row gets,
// and the `variants` array the node signs.

import { toMinorUnits } from "../money";
import { t } from "../i18n/i18n";
import { ListingInputError } from "./input_error";
import type { AttributeValue } from "./attribute_controls";

export interface VariantFormRow {
  variant_id: string;
  label: string;
  amount: string;
  sku: string;
  attributes: AttributeValue[];
  /// The label in each translation language of the offering.
  label_translations?: Array<{ lang: string; label: string }>;
}

export interface VariantParams {
  variants: Array<Record<string, unknown>>;
  lowestMinor: number | undefined;
}

const ID_SHAPE = /^[a-z0-9-]{1,32}$/;

/// Lower case, runs of other characters to `-`, trimmed, at most 32
/// characters. When nothing is left or the id is taken, the lowest free
/// `v<n>`.
export function variantIdFromLabel(label: string, taken: readonly string[]): string {
  const base = label
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32);
  if (base && !taken.includes(base)) return base;
  let n = 1;
  while (taken.includes(`v${n}`)) n += 1;
  return `v${n}`;
}

/// The `variants` array and the lowest amount, in minor units. Every number is
/// an integer.
export function variantParams(
  rows: readonly VariantFormRow[],
  lang: string,
  exponent: number,
  offeringCodes: readonly string[],
  translationLangs: readonly string[] = [],
): VariantParams {
  const variants: Array<Record<string, unknown>> = [];
  let lowestMinor: number | undefined;

  for (const row of rows) {
    const label = row.label.trim();
    if (!label) {
      throw new ListingInputError(t("listing-error-variant-label-required"));
    }
    const variant_id = row.variant_id.trim();
    if (!ID_SHAPE.test(variant_id)) {
      throw new ListingInputError(t("listing-error-variant-id"));
    }
    for (const attribute of row.attributes) {
      if (offeringCodes.includes(attribute.code)) {
        throw new ListingInputError(t("listing-error-attribute-twice"));
      }
    }
    const amountRaw = row.amount.trim();
    if (!amountRaw) {
      throw new ListingInputError(t("listing-error-variant-amount"));
    }
    let amount: number | undefined;
    try {
      amount = toMinorUnits(amountRaw, exponent);
    } catch {
      throw new ListingInputError(t("listing-error-variant-amount"));
    }
    if (amount === undefined) {
      throw new ListingInputError(t("listing-error-variant-amount"));
    }

    const labelText: Record<string, unknown> = { lang, text: label };
    if (translationLangs.length > 0) {
      const translations: Array<{ lang: string; text: string }> = [];
      for (const translationLang of translationLangs) {
        const translated = row.label_translations?.find((t) => t.lang === translationLang);
        const text = translated?.label.trim() ?? "";
        if (text === "") {
          throw new ListingInputError(t("listing-error-variant-label-translations"));
        }
        translations.push({ lang: translationLang, text });
      }
      labelText.translations = translations;
    }

    const variant: Record<string, unknown> = {
      variant_id,
      label: labelText,
      amount_minor: amount,
    };
    if (row.attributes.length > 0) variant.attributes = row.attributes;
    const sku = row.sku.trim();
    if (sku) variant.sku = sku;
    variants.push(variant);
    lowestMinor = lowestMinor === undefined ? amount : Math.min(lowestMinor, amount);
  }

  return { variants, lowestMinor };
}
