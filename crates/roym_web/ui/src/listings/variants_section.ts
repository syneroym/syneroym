// The "Kinds and sizes" part: one row per buyable version of the offering.

import { field, input, text } from "../dom";
import { t } from "../i18n/i18n";
import { attributesFor, type RawAttribute } from "../taxonomy/taxonomy";
import { attributeControls, type AttributeControls } from "./attribute_controls";
import { variantIdFromLabel, type VariantFormRow } from "./variants";

export const MAX_VARIANT_ROWS = 32;

interface Row {
  element: HTMLElement;
  label: HTMLInputElement;
  code: HTMLInputElement;
  amount: HTMLInputElement;
  sku: HTMLInputElement;
  attributesHost: HTMLElement;
  attributes: AttributeControls;
  translationsHost: HTMLElement;
  labelTranslations: Map<string, HTMLInputElement>;
}

export interface VariantsSection {
  element: HTMLElement;
  setCategories(codes: readonly string[]): void;
  /// The offering's translation languages; each row gets one label input per
  /// language.
  setLanguages(langs: readonly string[]): void;
  /// Fills the rows from a saved offering. A loaded row keeps its code.
  set(rows: readonly VariantFormRow[]): void;
  read(): VariantFormRow[];
  count(): number;
}

export function variantsSection(onChange?: () => void): VariantsSection {
  const element = document.createElement("fieldset");
  element.className = "listing-variants";
  element.appendChild(text("legend", t("listing-variants-heading")));
  const host = document.createElement("div");
  element.appendChild(host);

  const addBtn = text(
    "button",
    t("listing-variant-add"),
    "button listing-variant-add-btn",
  ) as HTMLButtonElement;
  addBtn.type = "button";
  element.appendChild(addBtn);

  const rows: Row[] = [];
  let attributes: readonly RawAttribute[] = [];
  let languages: readonly string[] = [];

  function refreshAttributes(row: Row) {
    const next = attributeControls(attributes, "listing-variant-attribute", [], row.attributes.raw());
    row.attributesHost.replaceChildren(next.root);
    row.attributes = next;
  }

  function refreshLabelTranslations(row: Row) {
    const kept = new Map(row.labelTranslations);
    row.labelTranslations.clear();
    row.translationsHost.replaceChildren();
    if (languages.length === 0) return;
    row.translationsHost.appendChild(
      text("span", t("listing-variant-label-translations"), "listing-variant-label-translations"),
    );
    for (const lang of languages) {
      const translated = input(t("listing-variant-label-in", { lang }));
      translated.className = `listing-variant-label-${lang}`;
      translated.lang = lang;
      translated.value = kept.get(lang)?.value ?? "";
      row.labelTranslations.set(lang, translated);
      row.translationsHost.appendChild(field(t("listing-variant-label-language", { lang }), translated));
    }
  }

  function updateAdd() {
    addBtn.disabled = rows.length >= MAX_VARIANT_ROWS;
  }

  function addRow(initial?: VariantFormRow) {
    if (rows.length >= MAX_VARIANT_ROWS) return;
    const element = document.createElement("div");
    element.className = "listing-variant-row";
    const label = input("");
    label.className = "listing-variant-label";
    const code = input("", initial?.variant_id ?? variantIdFromLabel("", rows.map((r) => r.code.value.trim())));
    code.className = "listing-variant-id";
    const amount = input("");
    amount.className = "listing-variant-amount";
    const sku = input("");
    sku.className = "listing-variant-sku";
    const attributesHost = document.createElement("div");
    attributesHost.className = "listing-variant-attributes";
    const translationsHost = document.createElement("div");
    translationsHost.className = "listing-variant-translations";
    const row: Row = {
      element,
      label,
      code,
      amount,
      sku,
      attributesHost,
      attributes: attributeControls(
        attributes,
        "listing-variant-attribute",
        initial?.attributes ?? [],
      ),
      translationsHost,
      labelTranslations: new Map(),
    };
    attributesHost.appendChild(row.attributes.root);
    if (initial) {
      label.value = initial.label;
      amount.value = initial.amount;
      sku.value = initial.sku;
    }
    refreshLabelTranslations(row);
    for (const translated of initial?.label_translations ?? []) {
      const control = row.labelTranslations.get(translated.lang);
      if (control) control.value = translated.label;
    }

    // The code follows the first label the owner writes, then stays as it is.
    // A label with no Latin letters, or an id another row holds, gets `v<n>`.
    let codeLocked = initial !== undefined;
    label.addEventListener("input", () => {
      if (codeLocked || label.value.trim() === "") return;
      const taken = rows
        .filter((other) => other !== row)
        .map((other) => other.code.value.trim());
      code.value = variantIdFromLabel(label.value, taken);
      codeLocked = true;
      onChange?.();
    });
    code.addEventListener("input", () => {
      codeLocked = true;
    });
    amount.addEventListener("input", () => onChange?.());

    const remove = text(
      "button",
      t("listing-variant-remove"),
      "button listing-variant-remove-btn",
    ) as HTMLButtonElement;
    remove.type = "button";
    remove.onclick = () => {
      const idx = rows.indexOf(row);
      if (idx !== -1) {
        rows.splice(idx, 1);
        element.remove();
        updateAdd();
        onChange?.();
      }
    };

    element.append(
      field(t("listing-variant-label"), label),
      field(t("listing-variant-id"), code),
      field(t("listing-variant-amount"), amount),
      field(t("listing-variant-sku"), sku),
      attributesHost,
      translationsHost,
      remove,
    );
    host.appendChild(element);
    rows.push(row);
    updateAdd();
    onChange?.();
  }

  addBtn.onclick = () => addRow();
  updateAdd();

  return {
    element,
    setCategories(codes: readonly string[]): void {
      attributes = attributesFor(codes);
      for (const row of rows) refreshAttributes(row);
    },
    setLanguages(langs: readonly string[]): void {
      languages = langs;
      for (const row of rows) refreshLabelTranslations(row);
    },
    set(values: readonly VariantFormRow[]): void {
      rows.splice(0).forEach((row) => row.element.remove());
      for (const row of values) addRow(row);
      updateAdd();
    },
    read(): VariantFormRow[] {
      return rows.map((row) => {
        const translated = [...row.labelTranslations.entries()]
          .map(([lang, control]) => ({ lang, label: control.value }))
          .filter((entry) => entry.label.trim() !== "");
        return {
          variant_id: row.code.value,
          label: row.label.value,
          amount: row.amount.value,
          sku: row.sku.value,
          attributes: row.attributes.read(),
          ...(translated.length > 0 ? { label_translations: translated } : {}),
        };
      });
    },
    count(): number {
      return rows.length;
    },
  };
}
