/// The translation rows of the listing editor: the three deal texts and each
/// service list item, for one translation language of the offering.

import { field, input, text } from "../dom";
import { t } from "../i18n/i18n";
import type { DealTextTranslation, ListingTranslation } from "./editor";

export interface ServiceLists {
  includes: string[];
  excludes: string[];
  prerequisites: string[];
}

const LIST_NAMES = ["includes", "excludes", "prerequisites"] as const;
type ListName = (typeof LIST_NAMES)[number];

export interface TranslationExtras {
  element: HTMLElement;
  read(): {
    deal: DealTextTranslation;
    lists: Pick<ListingTranslation, ListName>;
  };
  /// Fills the deal texts and list items from a saved offering.
  set(deal: DealTextTranslation, lists: Pick<ListingTranslation, ListName>): void;
  /// Rebuilds the item rows when the offering's own service lists change.
  refreshLists(): void;
}

export function translationExtras(
  lang: () => string,
  originals: () => ServiceLists,
): TranslationExtras {
  const element = document.createElement("div");
  element.className = "listing-translation-extras";
  const tag = lang();
  const listWord = (name: ListName): string =>
    name === "includes"
      ? t("listing-service-translation-includes")
      : name === "excludes"
        ? t("listing-service-translation-excludes")
        : t("listing-service-translation-prerequisites");

  const dealHeading = text("h5", t("listing-deal-translations-heading"), "listing-deal-translations-heading");
  const cancellation = input(t("listing-deal-cancellation"));
  cancellation.className = `listing-deal-cancellation-${tag}`;
  const refund = input(t("listing-deal-refund"));
  refund.className = `listing-deal-refund-${tag}`;
  const dispute = input(t("listing-deal-dispute"));
  dispute.className = `listing-deal-dispute-${tag}`;
  element.append(
    dealHeading,
    field(t("listing-deal-cancellation"), cancellation),
    field(t("listing-deal-refund"), refund),
    field(t("listing-deal-dispute"), dispute),
  );

  const listsElement = document.createElement("div");
  listsElement.className = "listing-service-translations";
  element.appendChild(listsElement);
  let listInputs: Record<ListName, HTMLInputElement[]> = {
    includes: [],
    excludes: [],
    prerequisites: [],
  };

  function refreshLists() {
    const kept = listInputs;
    listInputs = { includes: [], excludes: [], prerequisites: [] };
    listsElement.replaceChildren();
    const current = originals();
    for (const name of LIST_NAMES) {
      const items = current[name];
      if (items.length === 0) continue;
      listsElement.appendChild(
        text("h6", t("listing-service-translation-heading", { list: listWord(name) }), "listing-service-translation-heading"),
      );
      items.forEach((item, index) => {
        const control = input(item);
        control.className = `listing-service-translation-${name}-${index}`;
        control.value = kept[name][index]?.value ?? "";
        listInputs[name].push(control);
        listsElement.appendChild(field(item, control));
      });
    }
  }

  function readLists(): Pick<ListingTranslation, ListName> {
    const current = originals();
    const out: Pick<ListingTranslation, ListName> = {};
    for (const name of LIST_NAMES) {
      if (current[name].length === 0) continue;
      const translated = listInputs[name].map((control) => control.value.trim());
      if (translated.length === current[name].length && translated.every((item) => item !== "")) {
        out[name] = translated;
      }
    }
    return out;
  }

  refreshLists();

  return {
    element,
    read: () => ({
      deal: {
        lang: lang(),
        cancellation_terms: cancellation.value,
        refund_terms: refund.value,
        dispute_path: dispute.value,
      },
      lists: readLists(),
    }),
    set(deal: DealTextTranslation, lists: Pick<ListingTranslation, ListName>): void {
      cancellation.value = deal.cancellation_terms;
      refund.value = deal.refund_terms;
      dispute.value = deal.dispute_path;
      refreshLists();
      for (const name of LIST_NAMES) {
        const items = lists[name] ?? [];
        listInputs[name].forEach((control, index) => {
          control.value = items[index] ?? "";
        });
      }
    },
    refreshLists,
  };
}
