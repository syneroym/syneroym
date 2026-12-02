// The controls for the attribute values a set of categories offers.

import { field, input, select } from "../dom";
import { t } from "../i18n/i18n";
import {
  attributeLabel,
  choiceLabel,
  type RawAttribute,
  type RawAttributeValue,
  unitLabel,
} from "../taxonomy/taxonomy";
import { ListingInputError } from "./input_error";

export type AttributeScalar = string | number | boolean;

export interface AttributeValue {
  code: string;
  value: AttributeScalar;
}

export type AttributePrefix = "listing-attribute" | "listing-variant-attribute";

export interface AttributeControls {
  root: HTMLElement;
  read(): AttributeValue[];
  /// Every control's text, so a redraw keeps what the owner typed even when
  /// one field cannot be read as a value.
  raw(): Map<string, string>;
}

function oneControl(
  attribute: RawAttribute,
  prefix: AttributePrefix,
  current: AttributeScalar | undefined,
  raw: string | undefined,
): HTMLInputElement | HTMLSelectElement {
  const className = `${prefix}-${attribute.code}`;
  const definition: RawAttributeValue = attribute.value;
  let control: HTMLInputElement | HTMLSelectElement;
  switch (definition.type) {
    case "choice": {
      const options: Array<[string, string]> = [["", t("listing-attribute-unset")]];
      for (const choice of definition.choices) {
        options.push([choice, choiceLabel(attribute.code, choice)]);
      }
      const chosen = raw ?? (typeof current === "string" ? current : "");
      control = select(options, chosen);
      break;
    }
    case "number": {
      const number = input("", raw ?? (current === undefined ? "" : String(current)));
      number.type = "number";
      number.step = "1";
      control = number;
      break;
    }
    case "yes-no": {
      const chosen = raw ?? (current === true ? "yes" : current === false ? "no" : "");
      control = select(
        [
          ["", t("listing-attribute-unset")],
          ["yes", t("listing-attribute-yes")],
          ["no", t("listing-attribute-no")],
        ],
        chosen,
      );
      break;
    }
    case "text": {
      control = input("", raw ?? (typeof current === "string" ? current : ""));
      break;
    }
  }
  control.classList.add(className);
  return control;
}

/// The label of one attribute, with its unit when it has one.
function controlLabel(attribute: RawAttribute): string {
  const label = attributeLabel(attribute.code);
  if (attribute.value.type === "number" && attribute.value.unit) {
    return `${label} (${unitLabel(attribute.value.unit)})`;
  }
  return label;
}

function readOne(
  attribute: RawAttribute,
  control: HTMLInputElement | HTMLSelectElement,
): AttributeValue | undefined {
  const definition = attribute.value;
  const raw = control.value.trim();
  if (raw === "") return undefined;
  switch (definition.type) {
    case "yes-no":
      return { code: attribute.code, value: raw === "yes" };
    case "number": {
      const value = Number(raw);
      if (!Number.isSafeInteger(value)) {
        throw new ListingInputError(t("listing-error-attribute-number"));
      }
      return { code: attribute.code, value };
    }
    case "choice":
    case "text":
      return { code: attribute.code, value: raw };
  }
}

/// One control per attribute, in taxonomy order. Only the values that are
/// set are read back, so an empty control is never sent.
export function attributeControls(
  attributes: readonly RawAttribute[],
  prefix: AttributePrefix,
  values: readonly AttributeValue[] = [],
  rawValues?: ReadonlyMap<string, string>,
): AttributeControls {
  const root = document.createElement("div");
  root.className = "attribute-controls";
  const byCode = new Map(values.map((value) => [value.code, value.value]));
  const controls: Array<[RawAttribute, HTMLInputElement | HTMLSelectElement]> = [];

  for (const attribute of attributes) {
    const control = oneControl(
      attribute,
      prefix,
      byCode.get(attribute.code),
      rawValues?.get(attribute.code),
    );
    controls.push([attribute, control]);
    root.appendChild(field(controlLabel(attribute), control));
  }

  return {
    root,
    read(): AttributeValue[] {
      const out: AttributeValue[] = [];
      for (const [attribute, control] of controls) {
        const value = readOne(attribute, control);
        if (value !== undefined) out.push(value);
      }
      return out;
    },
    raw(): Map<string, string> {
      return new Map(controls.map(([attribute, control]) => [attribute.code, control.value]));
    },
  };
}
