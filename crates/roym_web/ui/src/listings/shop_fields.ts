/// The listing editor's shop address field and the note next to the status.
///
/// The shop address is the routing id of the owner's `catalog`. A person
/// pastes it once, as they paste the conversation address, because no service
/// can learn its own routing id.

import { text } from "../dom";
import { t } from "../i18n/i18n";

export interface ShopAddressField {
  element: HTMLElement;
  input: HTMLInputElement;
}

export function shopAddressField(value = ""): ShopAddressField {
  const element = document.createElement("label");
  element.className = "listing-shop-address-field";
  element.append(t("listing-label-shop-address"), " ");
  const input = document.createElement("input");
  input.type = "text";
  input.className = "listing-shop-address-input";
  input.value = value;
  element.appendChild(input);
  return { element, input };
}

/// What "Active" means once the shop reads are reachable: an active offering
/// is the one anybody with the address may see.
export function activeNote(): HTMLElement {
  return text("p", t("listing-active-visible-note"), "listing-active-note");
}

/// What a saved shop means: it has no status, so it is visible from the first
/// save to anyone who has the address.
export function shopVisibleNote(): HTMLElement {
  return text("p", t("shop-visible-note"), "shop-visible-note");
}
