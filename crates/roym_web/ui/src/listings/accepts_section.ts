// The "What you accept in return" section of the listing form: money (with
// methods and a payee), EEPs, and goods or services by category.

import { checkbox, field, input } from "../dom";
import { t } from "../i18n/i18n";
import { categoryPicker } from "../taxonomy/category_picker";
import { methodLabel, PAYMENT_METHODS } from "../taxonomy/taxonomy";
import type { AcceptFields } from "./editor";

/// Builds the section and a reader for its current values.
export function acceptsSection(): {
  element: HTMLFieldSetElement;
  set(fields: AcceptFields): void;
  read: () => AcceptFields;
} {
  const element = document.createElement("fieldset");
  element.className = "listing-block block-accepts";
  const title = document.createElement("legend");
  title.textContent = t("listing-accepts-heading");

  const money = checkbox(t("listing-accepts-money"), false);
  money.box.className = "accepts-currency-toggle";
  const methodsWrap = document.createElement("div");
  methodsWrap.className = "accepts-methods";
  const methodBoxes = PAYMENT_METHODS.map((method) => {
    const cb = checkbox(methodLabel(method), false);
    cb.box.value = method;
    cb.box.classList.add(`accepts-method-${method}`);
    methodsWrap.appendChild(cb.wrap);
    return cb.box;
  });
  const payee = input(t("listing-placeholder-payee"));
  payee.className = "accepts-payee-input";

  const eep = checkbox(t("listing-accepts-eep"), false);
  eep.box.className = "accepts-eep-toggle";

  const goods = checkbox(t("listing-accepts-goods"), false);
  goods.box.className = "accepts-goods-toggle";
  const categories = categoryPicker({ className: "accepts-categories", max: 8 });

  element.append(
    title,
    field(t("listing-accepts-money"), money.wrap),
    field(t("listing-label-methods"), methodsWrap),
    field(t("listing-label-payee"), payee),
    field(t("listing-accepts-eep"), eep.wrap),
    field(t("listing-accepts-goods"), goods.wrap),
    field(t("listing-accepts-goods-categories"), categories.root),
  );

  return {
    element,
    set(fields: AcceptFields): void {
      money.box.checked = fields.currency;
      for (const box of methodBoxes) box.checked = fields.methods.includes(box.value);
      payee.value = fields.payee;
      eep.box.checked = fields.eep;
      goods.box.checked = fields.goods;
      categories.set(fields.categories);
    },
    read: () => ({
      currency: money.box.checked,
      methods: methodBoxes.filter((box) => box.checked).map((box) => box.value),
      payee: payee.value,
      eep: eep.box.checked,
      goods: goods.box.checked,
      categories: categories.codes(),
    }),
  };
}
