/// The "Your shop" panel at the top of the Listings tab: a shop name, an
/// about text, images, named sections of the owner's own listings, and the
/// featured listings.

import { call } from "../rpc";
import { errText, field, input, text } from "../dom";
import { currentLanguage, t } from "../i18n/i18n";
import { textLangSelect } from "../i18n/text_lang";
import { imagesSection, type ListingImage } from "./images_section";
import { listingErrorText } from "./editor_parts";
import { ListingInputError } from "./input_error";
import { activeNote } from "./shop_fields";
import type { ListingOption } from "./links_section";

/// The most featured listings one shop may name.
export const MAX_FEATURED = 8;
/// The most listings the panel asks for. A shop with more sees a short note.
export const LIST_LIMIT = 500;

interface ListingListRow {
  intent_id: string;
  slug: string;
  title: string;
  status: string;
}

interface StorefrontGetOutput {
  envelope: string;
}

interface StorefrontPayloadView {
  name?: string;
  lang?: string;
  about?: { text?: string };
  images?: ListingImage[];
  collections?: Array<{ name?: { text?: string }; intent_ids?: string[] }>;
  featured?: string[];
}

interface SectionRow {
  element: HTMLElement;
  name: HTMLInputElement;
  boxes: Map<string, HTMLInputElement>;
}

export interface StorefrontEditor {
  element: HTMLElement;
  /// Loads the saved storefront and the owner's active listings once.
  load(): Promise<void>;
  /// The owner's active listings, in list order.
  activeListings(): ListingOption[];
}

/// `onSaved` runs after the node accepts a new storefront, so the screen can
/// draw anything else that changed.
export function storefrontEditor(
  onSaved: () => Promise<void>,
): StorefrontEditor {
  const element = document.createElement("div");
  element.className = "listing-shop storefront-editor";
  element.appendChild(text("h3", t("shop-heading")));

  const name = input(t("shop-name"));
  name.className = "storefront-name";
  // Under the name: who may see the shop once it is saved.
  const note = activeNote();

  const lang = textLangSelect("storefront-lang", currentLanguage());
  const about = document.createElement("textarea");
  about.className = "storefront-about";
  about.placeholder = t("shop-about");

  const images = imagesSection(() => lang.value);

  const sectionsHeading = text("h4", t("shop-sections"), "storefront-sections-heading");
  const sectionList = document.createElement("div");
  sectionList.className = "storefront-section-list";
  const addSectionButton = text(
    "button",
    t("shop-section-add"),
    "button storefront-section-add",
  ) as HTMLButtonElement;
  addSectionButton.type = "button";

  const featuredHeading = text("h4", t("shop-featured"), "storefront-featured-heading");
  const featuredList = document.createElement("div");
  featuredList.className = "storefront-featured-list";
  const featuredStatus = text("p", "", "storefront-featured-status");

  const listNote = text("p", "", "storefront-list-note");
  const saveButton = text("button", t("shop-save"), "button storefront-save") as HTMLButtonElement;
  const result = text("p", "", "storefront-save-result");

  let activeListings: ListingOption[] = [];
  const sections: SectionRow[] = [];
  const featuredBoxes = new Map<string, HTMLInputElement>();

  function listingTitle(listing: ListingOption): string {
    return listing.title || listing.intent_id;
  }

  function sectionCandidates(): ListingOption[] {
    return activeListings;
  }

  function addSection(section?: {
    name?: string;
    intent_ids?: string[];
  }): SectionRow {
    const row = document.createElement("div");
    row.className = "storefront-section";

    const nameInput = input(t("shop-section-name"), section?.name ?? "");
    nameInput.className = "storefront-section-name";

    const chosen = new Set(section?.intent_ids ?? []);
    const boxes = new Map<string, HTMLInputElement>();
    const list = document.createElement("div");
    list.className = "storefront-section-listings";
    for (const listing of sectionCandidates()) {
      const box = document.createElement("input");
      box.type = "checkbox";
      box.value = listing.intent_id;
      box.checked = chosen.has(listing.intent_id);
      box.className = "storefront-section-listing";
      const label = document.createElement("label");
      label.className = "checkbox-field";
      label.append(box, text("span", listingTitle(listing)));
      list.appendChild(label);
      boxes.set(listing.intent_id, box);
    }

    const remove = text(
      "button",
      t("shop-section-remove"),
      "button storefront-section-remove",
    ) as HTMLButtonElement;
    remove.type = "button";

    const sectionRow: SectionRow = { element: row, name: nameInput, boxes };
    remove.onclick = () => {
      const at = sections.indexOf(sectionRow);
      if (at !== -1) {
        sections.splice(at, 1);
        row.remove();
      }
    };

    row.append(field(t("shop-section-name"), nameInput), list, remove);
    return sectionRow;
  }

  function addSectionRow(section?: { name?: string; intent_ids?: string[] }) {
    const row = addSection(section);
    sections.push(row);
    sectionList.appendChild(row.element);
  }

  function buildFeatured() {
    featuredBoxes.clear();
    featuredList.replaceChildren();
    for (const listing of activeListings) {
      const box = document.createElement("input");
      box.type = "checkbox";
      box.value = listing.intent_id;
      box.className = "storefront-featured-listing";
      const label = document.createElement("label");
      label.className = "checkbox-field";
      label.append(box, text("span", listingTitle(listing)));
      box.onchange = () => {
        if (checkedFeatured().length > MAX_FEATURED) {
          box.checked = false;
          featuredStatus.textContent = t("shop-error-featured-too-many");
        } else {
          featuredStatus.textContent = "";
        }
      };
      featuredList.appendChild(label);
      featuredBoxes.set(listing.intent_id, box);
    }
  }

  function checkedFeatured(): string[] {
    return activeListings
      .filter((listing) => featuredBoxes.get(listing.intent_id)?.checked)
      .map((listing) => listing.intent_id);
  }

  function readSections(): Array<{ name: { lang: string; text: string }; intent_ids: string[] }> {
    return sections
      .map((section) => ({
        name: { lang: lang.value, text: section.name.value },
        intent_ids: activeListings
          .filter((listing) => section.boxes.get(listing.intent_id)?.checked)
          .map((listing) => listing.intent_id),
      }))
      .filter((section) => section.name.text.trim() !== "");
  }

  function fill(payload: StorefrontPayloadView) {
    name.value = payload.name ?? "";
    if (payload.lang) lang.value = payload.lang;
    about.value = payload.about?.text ?? "";
    images.set(payload.images ?? []);
    for (const section of payload.collections ?? []) {
      addSectionRow({
        name: section.name?.text ?? "",
        intent_ids: section.intent_ids ?? [],
      });
    }
    const chosen = new Set(payload.featured ?? []);
    for (const [intentId, box] of featuredBoxes) {
      box.checked = chosen.has(intentId);
    }
  }

  async function load() {
    result.textContent = "";
    try {
      const [saved, list] = await Promise.all([
        call<StorefrontGetOutput | null>("storefront.get"),
        call<{ intents: ListingListRow[] }>("intent.list", {
          status: "active",
          limit: LIST_LIMIT,
        }),
      ]);
      activeListings = (list.intents ?? []).map((row) => ({
        intent_id: row.intent_id,
        title: row.title || row.slug,
      }));
      if (list.intents.length >= LIST_LIMIT) {
        listNote.textContent = t("shop-list-truncated", {
          count: String(LIST_LIMIT),
        });
      }
      buildFeatured();
      if (saved) {
        const envelope = JSON.parse(saved.envelope) as {
          payload?: StorefrontPayloadView;
        };
        fill(envelope.payload ?? {});
      }
    } catch (err) {
      listNote.textContent = errText(err);
    }
  }

  addSectionButton.onclick = () => {
    addSectionRow();
  };

  saveButton.onclick = async () => {
    result.textContent = "";
    saveButton.disabled = true;
    try {
      const featured = checkedFeatured();
      if (featured.length > MAX_FEATURED) {
        throw new ListingInputError(t("shop-error-featured-too-many"));
      }
      const collections = readSections();
      const params: Record<string, unknown> = {
        name: name.value,
        lang: lang.value,
        images: images.references(),
        featured,
      };
      if (about.value.trim() !== "") {
        params.about = { lang: lang.value, text: about.value };
      }
      if (collections.length > 0) params.collections = collections;
      await call("storefront.set", params);
      result.textContent = t("shop-saved");
      await onSaved();
    } catch (err) {
      result.textContent = t("common-save-failed", { detail: listingErrorText(err) });
    } finally {
      saveButton.disabled = false;
    }
  };

  element.append(
    field(t("shop-name"), name),
    note,
    field(t("shop-language"), lang),
    field(t("shop-about"), about),
    images.element,
    sectionsHeading,
    sectionList,
    addSectionButton,
    featuredHeading,
    featuredList,
    featuredStatus,
    listNote,
    saveButton,
    result,
  );

  return {
    element,
    load,
    activeListings: () => activeListings,
  };
}
