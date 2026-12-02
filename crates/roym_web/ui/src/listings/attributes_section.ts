// The "Details of this listing" part: the attribute values of the chosen
// categories. A redraw keeps the values of the codes that are still shown.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { attributesFor, type RawAttribute } from "../taxonomy/taxonomy";
import { attributeControls, type AttributeControls, type AttributeValue } from "./attribute_controls";

export interface AttributesSection {
  element: HTMLElement;
  setCategories(codes: readonly string[]): void;
  read(): AttributeValue[];
}

export function attributesSection(): AttributesSection {
  const element = document.createElement("fieldset");
  element.className = "listing-attributes";
  element.appendChild(text("legend", t("listing-attributes-heading")));
  const host = document.createElement("div");
  element.appendChild(host);

  let current: AttributeControls = attributeControls([], "listing-attribute");
  let lastValues: AttributeValue[] = [];
  host.appendChild(current.root);

  function redraw(attributes: readonly RawAttribute[], values: readonly AttributeValue[]) {
    const next = attributeControls(attributes, "listing-attribute", values);
    host.replaceChildren(next.root);
    current = next;
  }

  return {
    element,
    setCategories(codes: readonly string[]): void {
      try {
        lastValues = current.read();
      } catch {
        // A number the owner is still typing stays out of the redraw.
      }
      redraw(attributesFor(codes), lastValues);
    },
    read(): AttributeValue[] {
      const values = current.read();
      lastValues = values;
      return values;
    },
  };
}
