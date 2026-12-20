// The browse result cards: one card per checked result, then the notes a page
// must carry (hidden results, a truncated read, another currency) and More.

import { text } from "../dom";
import { manifestFor } from "../extensions/registry";
import { currentLanguage, t } from "../i18n/i18n";
import { openTab } from "../navigation";
import { askOwner } from "../screens/ask";
import { renderAsListedTap } from "../screens/as_listed_tap";
import { shownLine } from "../screens/tap_terms";
import type { BrowseAnswer, ShownPage, ShownResult } from "./browse_client";
import { drawOfferingText } from "./offering_text";
import { offeringPrice, readPayload, type Payload } from "./payload";
import { inlinePicture, photoButton } from "./photo";
import { priceWords } from "./price";

export interface ResultActions {
  onOpen: (shown: ShownResult, payload: Payload) => void;
  onOpenShop?: (shown: ShownResult, payload: Payload) => void;
  onMore?: () => void;
  /// Extra lines a caller needs under one card (the exchange's membership
  /// verdict, for example).
  extra?: (shown: ShownResult, card: HTMLElement) => void;
  /// The exchange this page came from, recorded on an enquiry made here.
  foundAt?: string;
}

/// The label of the one variant a filter matched, in the reader's language.
/// A filter that named no variant, or more than one, gives no label.
function oneVariantLabel(shown: ShownResult, payload: Payload): string | undefined {
  const ids = shown.check.variant_ids ?? [];
  if (ids.length !== 1) return undefined;
  const variant = payload.variants.find((entry) => entry.variant_id === ids[0]);
  return variant ? (shownLine(variant.label, currentLanguage())?.text ?? undefined) : undefined;
}

function ask(payload: Payload, variant?: string, foundAt?: string): Promise<void> {
  return askOwner({
    conversationAddress: payload.conversation_address,
    listingId: payload.intent_id,
    categories: payload.categories,
    title: payload.title,
    variant,
    foundAt,
  });
}

function resultCard(shown: ShownResult, actions: ResultActions): HTMLElement {
  const card = document.createElement("div");
  card.className = "shop-result";
  card.dataset.intentId = shown.intentId;
  card.dataset.variantIds = (shown.check.variant_ids ?? []).join(",");
  const payload = readPayload(shown.result.envelope);
  if (payload === null) {
    card.appendChild(text("p", t("shop-result-unreadable"), "shop-result-unreadable"));
    return card;
  }
  if (shown.thumbDataUrl) {
    card.appendChild(inlinePicture(shown.thumbDataUrl, payload.title));
  } else if (shown.showPhotoHash && shown.check.shop_address) {
    card.appendChild(
      photoButton(shown.check.shop_address, shown.showPhotoHash, payload.title),
    );
  }
  drawOfferingText(card, payload, "card");
  const price = offeringPrice(payload, shown.check.variant_ids ?? []);
  if (price !== null) {
    card.appendChild(
      text("div", priceWords(price, payload.product?.unit), "shop-result-price"),
    );
  }
  const actionsRow = document.createElement("div");
  actionsRow.className = "shop-result-actions";
  const openShop = actions.onOpenShop
    ? (text("button", t("exchanges-open-shop-button"), "button shop-result-open-shop") as HTMLButtonElement)
    : null;
  if (openShop && actions.onOpenShop) {
    openShop.onclick = () => actions.onOpenShop?.(shown, payload);
  }
  const open = text("button", t("shop-open-button"), "button shop-result-open") as HTMLButtonElement;
  open.onclick = () => actions.onOpen(shown, payload);
  const askButton = text("button", t("shop-ask-button"), "button shop-result-ask") as HTMLButtonElement;
  const variantLabel = oneVariantLabel(shown, payload);
  askButton.onclick = async () => {
    askButton.disabled = true;
    try {
      await ask(payload, variantLabel, actions.foundAt);
    } finally {
      askButton.disabled = false;
    }
  };
  if (openShop) actionsRow.appendChild(openShop);
  actionsRow.append(open, askButton);
  card.appendChild(actionsRow);
  actions.extra?.(shown, card);

  const extension = payload.extension ?? undefined;
  const reserved = extension !== undefined && manifestFor(extension)?.hooks?.includes("reserve");
  if (shown.check.can_agree_as_listed && !reserved) {
    const agree = text(
      "button",
      t("shop-agree-button"),
      "button shop-result-agree",
    ) as HTMLButtonElement;
    const tapHost = document.createElement("div");
    tapHost.className = "shop-result-tap";
    agree.onclick = () => {
      agree.disabled = true;
      renderAsListedTap(
        tapHost,
        {
          loadEnvelope: async () => shown.result.envelope,
          conversationAddress: payload.conversation_address,
          foundAt: actions.foundAt,
        },
        async (conversationId) => {
          await openTab("messages", { conversationId });
        },
      );
    };
    card.append(agree, tapHost);
  }
  return card;
}

/// Draws one page. `answer` is the source's own statement about the page, so
/// the truncated and currency lines are its claim, not this node's.
export function renderResults(
  host: HTMLElement,
  page: ShownPage,
  answer: BrowseAnswer,
  actions: ResultActions,
): void {
  host.replaceChildren();
  host.className = "shop-results";
  const hidden = page.hidden + page.repeated;
  if (hidden > 0) {
    host.appendChild(text("p", t("shop-hidden", { count: hidden }), "shop-hidden"));
  }
  if (page.shown.length === 0) {
    if (!answer.truncated.results) {
      host.appendChild(text("p", t("shop-no-offerings"), "shop-no-offerings"));
    }
  } else {
    for (const shown of page.shown) {
      host.appendChild(resultCard(shown, actions));
    }
  }
  if (answer.truncated.results) {
    host.appendChild(text("p", t("shop-truncated"), "shop-truncated"));
  }
  if (answer.skipped_currency.count > 0) {
    host.appendChild(
      text(
        "p",
        t("shop-skipped-currency", {
          count: answer.skipped_currency.count,
          atLeast: answer.skipped_currency.at_least ? t("shop-at-least") : "",
        }),
        "shop-skipped-currency",
      ),
    );
  }
  if (answer.next_cursor && actions.onMore) {
    const more = text("button", t("shop-more"), "button shop-more") as HTMLButtonElement;
    more.onclick = () => {
      more.disabled = true;
      actions.onMore?.();
    };
    host.appendChild(more);
  }
}
