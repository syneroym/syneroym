// One offering's page: pictures, attributes, kinds, price, unit and links,
// with the two actions at the end. The page always uses the version it
// loaded; a list result may pass its already verified envelope.

import { text } from "../dom";
import { manifestFor } from "../extensions/registry";
import { currentLanguage, t } from "../i18n/i18n";
import { openTab } from "../navigation";
import { intentLink, parseLink, type RecordLink } from "../records/link";
import { resolveIntentLink } from "../records/resolve";
import { call } from "../rpc";
import { askOwner } from "../screens/ask";
import { renderAsListedTap } from "../screens/as_listed_tap";
import { shownLine } from "../screens/tap_terms";
import { viewSlot } from "../reputation/view_slot";
import {
  attributeLabel,
  attributeByCode,
  choiceLabel,
  unitLabel,
  type RawAttribute,
} from "../taxonomy/taxonomy";
import { drawOfferingText } from "./offering_text";
import { drawDemandAction } from "./demand_form";
import { offeringPrice, readPayload, type Payload, type PayloadAttribute } from "./payload";
import { photoButton } from "./photo";
import { priceWords } from "./price";

export interface OfferingState {
  ownerDid: string;
  shopAddress: string;
  intentId: string;
  envelope?: string;
  /// The node's verdict on "Agree as listed", when the caller already holds
  /// it. A page loaded by id reads it from `intent.verify`.
  canAgreeAsListed?: boolean;
  /// Where the person found it; see `ShopTabState`.
  foundAt?: string;
}

interface VerifyAnswer {
  verified: boolean;
  payload?: unknown;
  can_agree_as_listed?: boolean;
}

function valueWord(attribute: RawAttribute | undefined, value: PayloadAttribute["value"]): string {
  if (attribute === undefined) return String(value);
  switch (attribute.value.type) {
    case "choice":
      return typeof value === "string" ? choiceLabel(attribute.code, value) : String(value);
    case "number":
      if (typeof value !== "number") return String(value);
      return attribute.value.unit ? `${value} ${unitLabel(attribute.value.unit)}` : String(value);
    case "yes-no":
      if (typeof value !== "boolean") return String(value);
      return value ? t("shop-yes") : t("shop-no");
    case "text":
      return String(value);
  }
}

function typeMatches(attribute: RawAttribute, value: PayloadAttribute["value"]): boolean {
  switch (attribute.value.type) {
    case "number":
      return typeof value === "number";
    case "yes-no":
      return typeof value === "boolean";
    case "choice":
    case "text":
      return typeof value === "string";
  }
}

function valueLine(attribute: PayloadAttribute): HTMLElement {
  const definition = attributeByCode(attribute.code);
  const shown =
    definition === undefined || !typeMatches(definition, attribute.value)
      ? `${attribute.code}: ${attribute.value}`
      : `${attributeLabel(attribute.code)}: ${valueWord(definition, attribute.value)}`;
  return text("li", shown, "shop-attribute");
}

function drawAttributes(host: HTMLElement, payload: Payload): void {
  if (payload.attributes.length === 0) return;
  host.appendChild(text("h3", t("shop-attributes"), "shop-attributes-heading"));
  const list = document.createElement("ul");
  list.className = "shop-attribute-list";
  for (const attribute of payload.attributes) list.appendChild(valueLine(attribute));
  host.appendChild(list);
}

function drawVariants(host: HTMLElement, payload: Payload, readerLang: string): void {
  if (payload.variants.length === 0) return;
  host.appendChild(text("h3", t("shop-variants"), "shop-variants-heading"));
  const currency = payload.price?.currency;
  for (const variant of payload.variants) {
    const row = document.createElement("div");
    row.className = "shop-variant";
    const label = shownLine(variant.label, readerLang);
    const labelText = text("span", label?.text ?? variant.variant_id, "shop-variant-label");
    if (label) labelText.setAttribute("lang", label.lang);
    row.append(labelText);
    if (currency !== undefined) {
      row.append(
        text(
          "span",
          priceWords(
            { kind: "amount", amountMinor: variant.amount_minor, currency, from: false },
            payload.product?.unit,
          ),
          "shop-variant-price",
        ),
      );
    }
    for (const attribute of variant.attributes) row.appendChild(valueLine(attribute));
    host.appendChild(row);
  }
}

/// A choice of one kind above the actions, so "Ask" can name the kind the
/// person wants. The chosen label goes into the enquiry form; with no choice
/// the form names the offering alone.
function askVariantChoices(
  payload: Payload,
  readerLang: string,
  onChoose: (label: string) => void,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "shop-offering-ask-variants";
  wrap.appendChild(
    text("p", t("as-listed-variant-heading"), "shop-offering-variant-heading"),
  );
  for (const variant of payload.variants) {
    const row = document.createElement("label");
    row.className = "shop-offering-variant";
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "shop-offering-ask-variant";
    input.value = variant.variant_id;
    const label = shownLine(variant.label, readerLang);
    input.onchange = () => onChoose(label?.text ?? variant.variant_id);
    const line = text("span", label?.text ?? variant.variant_id, "shop-offering-variant-label");
    if (label) line.setAttribute("lang", label.lang);
    row.append(input, line);
    wrap.appendChild(row);
  }
  return wrap;
}

function drawLinks(host: HTMLElement, payload: Payload, state: OfferingState): void {
  if (payload.links.length === 0) return;
  host.appendChild(text("h3", t("shop-links"), "shop-links-heading"));
  for (const link of payload.links) {
    const parsed = parseLink(link.link);
    if ("error" in parsed) continue;
    const row = document.createElement("div");
    row.className = "shop-link";
    row.appendChild(text("span", link.relation, "shop-link-relation"));
    const show = text("button", t("shop-link-show"), "button shop-link-show") as HTMLButtonElement;
    const out = text("span", "", "shop-link-out");
    show.onclick = async () => {
      show.disabled = true;
      const resolved = await resolveIntentLink(parsed, link.shop_address, state.shopAddress);
      if ("failed" in resolved) {
        out.textContent = t("shop-link-failed");
      } else {
        const target = resolved.verdict.payload as { title?: string } | undefined;
        out.textContent = target?.title ?? parsed.id;
      }
      show.disabled = false;
    };
    row.append(show, out);
    host.appendChild(row);
  }
}

function failureWord(failure: "not-found" | "unreachable" | "mismatch"): string {
  if (failure === "not-found") return t("shop-offering-withdrawn");
  if (failure === "unreachable") return t("shop-offering-unreachable");
  return t("shop-offering-not-found");
}

interface LoadedOffering {
  envelope: string;
  payload: Payload;
  canAgreeAsListed?: boolean;
}

async function load(
  state: OfferingState,
): Promise<LoadedOffering | { failure: "not-found" | "unreachable" | "mismatch" }> {
  if (state.envelope) {
    let verdict: VerifyAnswer;
    try {
      verdict = await call<VerifyAnswer>("intent.verify", { envelope: state.envelope });
    } catch {
      return { failure: "mismatch" };
    }
    if (!verdict.verified) return { failure: "mismatch" };
    const payload = readPayload(state.envelope);
    if (payload === null) return { failure: "mismatch" };
    if (payload.status !== "active") return { failure: "not-found" };
    return {
      envelope: state.envelope,
      payload,
      canAgreeAsListed: state.canAgreeAsListed ?? verdict.can_agree_as_listed,
    };
  }
  const link: RecordLink = intentLink(state.ownerDid, state.intentId);
  const resolved = await resolveIntentLink(link, state.shopAddress, state.shopAddress);
  if ("failed" in resolved) return { failure: resolved.failed };
  const payload = readPayload(resolved.envelope);
  if (payload === null) return { failure: "mismatch" };
  const verdict = resolved.verdict as { can_agree_as_listed?: boolean };
  return {
    envelope: resolved.envelope,
    payload,
    // A caller's value describes the version it held; this page shows the
    // version it just loaded, so only that version's verdict counts.
    canAgreeAsListed: verdict.can_agree_as_listed,
  };
}

export async function renderOfferingPage(
  host: HTMLElement,
  state: OfferingState,
  onBack: () => void,
): Promise<void> {
  host.replaceChildren();
  const back = text("button", t("shop-offering-back"), "button shop-offering-back") as HTMLButtonElement;
  back.onclick = onBack;
  host.appendChild(back);
  const loaded = await load(state);
  if ("failure" in loaded) {
    host.appendChild(text("p", failureWord(loaded.failure), "shop-offering-error"));
    return;
  }
  const { envelope, payload, canAgreeAsListed } = loaded;
  const readerLang = currentLanguage();
  drawOfferingText(host, payload, "page");

  if (payload.images.length > 0) {
    const pictures = document.createElement("div");
    pictures.className = "shop-offering-pictures";
    for (const image of payload.images) {
      pictures.appendChild(
        photoButton(state.shopAddress, image.hash, image.alt, {
          bytes: image.bytes,
          mediaType: image.media_type,
        }),
      );
    }
    host.appendChild(pictures);
  }

  const price = offeringPrice(payload);
  if (price !== null) {
    host.appendChild(
      text("p", priceWords(price, payload.product?.unit), "shop-offering-price"),
    );
  }
  drawAttributes(host, payload);
  drawVariants(host, payload, readerLang);
  drawLinks(host, payload, state);

  const linkFromMine = text(
    "button",
    t("shop-link-from-mine"),
    "button shop-link-from-mine",
  ) as HTMLButtonElement;
  const linkPanel = document.createElement("div");
  linkPanel.className = "shop-link-from-mine-panel";
  linkFromMine.onclick = async () => {
    linkFromMine.disabled = true;
    const { openLinkFromListing } = await import("./link_from_listing");
    await openLinkFromListing(linkPanel, {
      ownerDid: state.ownerDid,
      shopAddress: state.shopAddress,
      intentId: payload.intent_id,
      title: payload.title,
    });
    linkFromMine.disabled = false;
  };
  const linkRow = document.createElement("div");
  linkRow.className = "shop-link-from-mine-row";
  linkRow.append(linkFromMine, linkPanel);
  host.appendChild(linkRow);

  let askVariant: string | undefined;
  if (payload.variants.length > 0) {
    host.appendChild(askVariantChoices(payload, readerLang, (label) => {
      askVariant = label;
    }));
  }

  host.appendChild(viewSlot({
      subject: state.ownerDid,
      place: `offering:${state.intentId}`,
      foundAt: state.foundAt,
    }));

  const actions = document.createElement("div");
  actions.className = "shop-offering-actions";
  const ask = text("button", t("shop-ask-button"), "button shop-offering-ask") as HTMLButtonElement;
  ask.onclick = async () => {
    ask.disabled = true;
    try {
      await askOwner({
        conversationAddress: payload.conversation_address,
        listingId: payload.intent_id,
        categories: payload.categories,
        title: payload.title,
        variant: askVariant,
        foundAt: state.foundAt,
      });
    } finally {
      ask.disabled = false;
    }
  };
  actions.appendChild(ask);
  await drawDemandAction(actions, {
    ownerDid: state.ownerDid,
    envelope,
    variants: payload.variants.map((variant) => ({
      variant_id: variant.variant_id,
      label: { text: variant.label.text },
    })),
  });
  const extension = payload.extension ?? undefined;
  const reserved = extension !== undefined && manifestFor(extension)?.hooks?.includes("reserve");
  if (!reserved && canAgreeAsListed === true) {
    const agree = text(
      "button",
      t("shop-agree-button"),
      "button shop-offering-agree",
    ) as HTMLButtonElement;
    const tapHost = document.createElement("div");
    tapHost.className = "shop-offering-tap";
    agree.onclick = () => {
      agree.disabled = true;
      renderAsListedTap(
        tapHost,
        {
          loadEnvelope: async () => envelope,
          conversationAddress: payload.conversation_address,
          foundAt: state.foundAt,
        },
        async (conversationId) => {
          await openTab("messages", { conversationId });
        },
      );
    };
    actions.append(agree, tapHost);
  }
  host.appendChild(actions);
}
