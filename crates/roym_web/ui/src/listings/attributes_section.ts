// The "Details of this listing" part: the attribute values of the chosen
// categories. A redraw keeps the values of the codes that are still shown.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { attributesFor, type RawAttribute } from "../taxonomy/taxonomy";
import { attributeControls, type AttributeControls, type AttributeValue } from "./attribute_controls";

export interface AttributesSection {
  element: HTMLElement;
  setCategories(codes: readonly string[]): void;
  /// Fills the controls from a saved offering's values.
  setValues(values: readonly AttributeValue[]): void;
  read(): AttributeValue[];
}

export function attributesSection(): AttributesSection {
  const element = document.createElement("fieldset");
  element.className = "listing-attributes";
  element.appendChild(text("legend", t("listing-attributes-heading")));
  const host = document.createElement("div");
  element.appendChild(host);

  let codes: readonly string[] = [];
  let current: AttributeControls = attributeControls([], "listing-attribute");
  host.appendChild(current.root);

  function redraw(attributes: readonly RawAttribute[], raw: ReadonlyMap<string, string>) {
    const next = attributeControls(attributes, "listing-attribute", [], raw);
    host.replaceChildren(next.root);
    current = next;
  }

  return {
    element,
    setCategories(nextCodes: readonly string[]): void {
      codes = nextCodes;
      redraw(attributesFor(codes), current.raw());
    },
    setValues(values: readonly AttributeValue[]): void {
      const raw = new Map(
        values.map((value): [string, string] => [
          value.code,
          typeof value.value === "boolean" ? (value.value ? "yes" : "no") : String(value.value),
        ]),
      );
      redraw(attributesFor(codes), raw);
    },
    read(): AttributeValue[] {
      return current.read();
    },
  };
}
