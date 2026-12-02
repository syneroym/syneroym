// The "Kinds and sizes" part: one row per buyable version of the offering.

import { field, input, text } from "../dom";
import { t } from "../i18n/i18n";
import { attributesFor, type RawAttribute } from "../taxonomy/taxonomy";
import {
  attributeControls,
  type AttributeControls,
  type AttributeValue,
} from "./attribute_controls";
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
  /// The last values that read without an error, so a redraw does not lose them.
  lastValues: AttributeValue[];
}

export interface VariantsSection {
  element: HTMLElement;
  setCategories(codes: readonly string[]): void;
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

  function refreshAttributes(row: Row) {
    try {
      row.lastValues = row.attributes.read();
    } catch {
      // A number the owner is still typing stays out of the redraw.
    }
    const next = attributeControls(attributes, "listing-variant-attribute", row.lastValues);
    row.attributesHost.replaceChildren(next.root);
    row.attributes = next;
  }

  function updateAdd() {
    addBtn.disabled = rows.length >= MAX_VARIANT_ROWS;
  }

  function addRow() {
    if (rows.length >= MAX_VARIANT_ROWS) return;
    const element = document.createElement("div");
    element.className = "listing-variant-row";
    const label = input("");
    label.className = "listing-variant-label";
    const code = input("", variantIdFromLabel("", rows.map((r) => r.code.value.trim())));
    code.className = "listing-variant-id";
    const amount = input("");
    amount.className = "listing-variant-amount";
    const sku = input("");
    sku.className = "listing-variant-sku";
    const attributesHost = document.createElement("div");
    attributesHost.className = "listing-variant-attributes";
    const row: Row = {
      element,
      label,
      code,
      amount,
      sku,
      attributesHost,
      attributes: attributeControls(attributes, "listing-variant-attribute"),
      lastValues: [],
    };
    attributesHost.appendChild(row.attributes.root);

    // The code follows the first label the owner writes, then stays as it is.
    // A label with no Latin letters, or an id another row holds, gets `v<n>`.
    let codeLocked = false;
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
    read(): VariantFormRow[] {
      return rows.map((row) => ({
        variant_id: row.code.value,
        label: row.label.value,
        amount: row.amount.value,
        sku: row.sku.value,
        attributes: row.attributes.read(),
      }));
    },
    count(): number {
      return rows.length;
    },
  };
}
