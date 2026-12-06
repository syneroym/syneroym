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
import { shopVisibleNote } from "./shop_fields";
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

/// A translation of a text, as the record carries it.
interface TextTranslationView {
  lang: string;
  text: string;
}

/// A text with its translations, as the record carries it.
interface LocalTextView {
  lang?: string;
  text?: string;
  translations?: TextTranslationView[];
}

/// A text the panel saves, with the translations it kept.
interface LocalTextSave {
  lang: string;
  text: string;
  translations?: TextTranslationView[];
}

interface StorefrontPayloadView {
  name?: string;
  lang?: string;
  about?: LocalTextView;
  images?: ListingImage[];
  collections?: Array<{ name?: LocalTextView; intent_ids?: string[] }>;
  featured?: string[];
}

interface SectionRow {
  element: HTMLElement;
  name: HTMLInputElement;
  list: HTMLElement;
  boxes: Map<string, HTMLInputElement>;
  translationsHost: HTMLElement;
  translations: TranslationRow[];
  /// Saved ids the panel cannot show because the active list was cut.
  hiddenIds: string[];
}

interface TranslationRow {
  element: HTMLElement;
  lang: HTMLSelectElement;
  text: HTMLInputElement;
}

export interface StorefrontEditor {
  element: HTMLElement;
  /// Loads the saved storefront and the owner's active listings once.
  load(): Promise<void>;
  /// Re-reads the owner's active listings after a listing changes.
  refreshListings(): Promise<void>;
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
  const note = shopVisibleNote();

  const lang = textLangSelect("storefront-lang", currentLanguage());
  const about = document.createElement("textarea");
  about.className = "storefront-about";
  about.placeholder = t("shop-about");

  const aboutTranslationsHost = document.createElement("div");
  aboutTranslationsHost.className = "storefront-about-translations";
  const aboutTranslations: TranslationRow[] = [];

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
  let loadedFeatured: string[] = [];
  let listTruncated = false;

  function listingTitle(listing: ListingOption): string {
    return listing.title || listing.intent_id;
  }

  function listingOption(row: ListingListRow): ListingOption {
    return {
      intent_id: row.intent_id,
      slug: row.slug,
      title: row.title || row.slug,
    };
  }

  function checkedIds(boxes: Map<string, HTMLInputElement>): Set<string> {
    const checked = new Set<string>();
    for (const [intentId, box] of boxes) {
      if (box.checked) checked.add(intentId);
    }
    return checked;
  }

  function updateListNote(count: number) {
    listTruncated = count >= LIST_LIMIT;
    listNote.textContent = listTruncated
      ? t("shop-list-truncated", { count: String(LIST_LIMIT) })
      : "";
  }

  /// Draws one tick list from the current active listings, keeping the ticks
  /// of the ids still there.
  function listingBoxes(
    host: HTMLElement,
    boxClass: string,
    boxes: Map<string, HTMLInputElement>,
    chosen: Set<string>,
    onChange?: (box: HTMLInputElement) => void,
  ) {
    boxes.clear();
    host.replaceChildren();
    for (const listing of activeListings) {
      const box = document.createElement("input");
      box.type = "checkbox";
      box.value = listing.intent_id;
      box.checked = chosen.has(listing.intent_id);
      box.className = boxClass;
      const label = document.createElement("label");
      label.className = "checkbox-field";
      label.append(box, text("span", listingTitle(listing)));
      host.appendChild(label);
      boxes.set(listing.intent_id, box);
      if (onChange) box.onchange = () => onChange(box);
    }
  }

  function addSection(section?: {
    name?: LocalTextView;
    intent_ids?: string[];
  }): SectionRow {
    const row = document.createElement("div");
    row.className = "storefront-section";

    const nameInput = input(t("shop-section-name"), section?.name?.text ?? "");
    nameInput.className = "storefront-section-name";

    const list = document.createElement("div");
    list.className = "storefront-section-listings";
    const boxes = new Map<string, HTMLInputElement>();

    const visible = new Set(activeListings.map((listing) => listing.intent_id));
    const savedIds = section?.intent_ids ?? [];
    const chosen = new Set(savedIds.filter((id) => visible.has(id)));

    const remove = text(
      "button",
      t("shop-section-remove"),
      "button storefront-section-remove",
    ) as HTMLButtonElement;
    remove.type = "button";

    const translationsHost = document.createElement("div");
    translationsHost.className = "storefront-section-translations";
    const translations: TranslationRow[] = [];

    const sectionRow: SectionRow = {
      element: row,
      name: nameInput,
      list,
      boxes,
      translationsHost,
      translations,
      hiddenIds: listTruncated ? savedIds.filter((id) => !visible.has(id)) : [],
    };
    listingBoxes(list, "storefront-section-listing", boxes, chosen);
    addTranslationRows(
      translationsHost,
      translations,
      section?.name?.translations,
      section?.name?.lang ?? lang.value,
      t("shop-section-name"),
    );

    remove.onclick = () => {
      const at = sections.indexOf(sectionRow);
      if (at !== -1) {
        sections.splice(at, 1);
        row.remove();
      }
    };

    row.append(
      field(t("shop-section-name"), nameInput),
      translationsHost,
      list,
      remove,
    );
    return sectionRow;
  }

  function addSectionRow(section?: {
    name?: LocalTextView;
    intent_ids?: string[];
  }) {
    const row = addSection(section);
    sections.push(row);
    sectionList.appendChild(row.element);
  }

  function buildFeatured(chosen: Set<string>) {
    listingBoxes(
      featuredList,
      "storefront-featured-listing",
      featuredBoxes,
      chosen,
      (box) => {
        if (checkedIds(featuredBoxes).size > MAX_FEATURED) {
          box.checked = false;
          featuredStatus.textContent = t("shop-error-featured-too-many");
        } else {
          featuredStatus.textContent = "";
        }
      },
    );
  }

  function checkedFeatured(): string[] {
    return activeListings
      .filter((listing) => featuredBoxes.get(listing.intent_id)?.checked)
      .map((listing) => listing.intent_id);
  }

  /// The translations a text keeps: one row per author translation, never one
  /// in the text's own language.
  function addTranslationRows(
    host: HTMLElement,
    rows: TranslationRow[],
    translations: TextTranslationView[] | undefined,
    ownLang: string,
    placeholder: string,
  ) {
    rows.splice(0).forEach((row) => row.element.remove());
    host.replaceChildren();
    const shown = (translations ?? []).filter((translation) => translation.lang !== ownLang);
    if (shown.length === 0) return;
    host.appendChild(text("h5", t("shop-translations-heading"), "storefront-translations-heading"));
    for (const translation of shown) {
      const rowEl = document.createElement("div");
      rowEl.className = "storefront-translation-row";
      const rowLang = textLangSelect("shop-translation-lang", translation.lang);
      const rowText = input(placeholder, translation.text);
      rowText.className = "storefront-translation-text";
      const remove = text(
        "button",
        t("shop-translation-remove"),
        "button storefront-translation-remove",
      ) as HTMLButtonElement;
      remove.type = "button";
      const row: TranslationRow = { element: rowEl, lang: rowLang, text: rowText };
      remove.onclick = () => {
        const at = rows.indexOf(row);
        if (at !== -1) {
          rows.splice(at, 1);
          rowEl.remove();
        }
      };
      rowEl.append(field(t("shop-translation-language"), rowLang), rowText, remove);
      rows.push(row);
      host.appendChild(rowEl);
    }
  }

  function readTranslations(
    rows: readonly TranslationRow[],
    ownLang: string,
  ): TextTranslationView[] | undefined {
    const translations = rows
      .map((row) => ({ lang: row.lang.value, text: row.text.value.trim() }))
      .filter((translation) => translation.text !== "" && translation.lang !== ownLang);
    return translations.length > 0 ? translations : undefined;
  }

  function readSections(): Array<{ name: LocalTextSave; intent_ids: string[] }> {
    const visible = new Set(activeListings.map((listing) => listing.intent_id));
    return sections
      .map((section) => {
        const text: LocalTextSave = { lang: lang.value, text: section.name.value };
        const translations = readTranslations(section.translations, lang.value);
        if (translations) text.translations = translations;
        const ids = activeListings
          .filter((listing) => section.boxes.get(listing.intent_id)?.checked)
          .map((listing) => listing.intent_id);
        if (listTruncated) {
          for (const id of section.hiddenIds) {
            if (!visible.has(id) && !ids.includes(id)) ids.push(id);
          }
        }
        return { name: text, intent_ids: ids };
      })
      .filter((section) => section.name.text.trim() !== "");
  }

  function fill(payload: StorefrontPayloadView) {
    name.value = payload.name ?? "";
    if (payload.lang) lang.value = payload.lang;
    about.value = payload.about?.text ?? "";
    addTranslationRows(
      aboutTranslationsHost,
      aboutTranslations,
      payload.about?.translations,
      payload.about?.lang ?? lang.value,
      t("shop-about"),
    );
    images.set(payload.images ?? []);
    for (const section of payload.collections ?? []) {
      addSectionRow({ name: section.name, intent_ids: section.intent_ids ?? [] });
    }
    loadedFeatured = payload.featured ?? [];
    const chosen = new Set(loadedFeatured);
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
      const rows = list.intents ?? [];
      activeListings = rows.map(listingOption);
      updateListNote(rows.length);
      buildFeatured(new Set());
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

  async function refreshListings() {
    try {
      const list = await call<{ intents: ListingListRow[] }>("intent.list", {
        status: "active",
        limit: LIST_LIMIT,
      });
      const rows = list.intents ?? [];
      activeListings = rows.map(listingOption);
      updateListNote(rows.length);
      buildFeatured(checkedIds(featuredBoxes));
      for (const section of sections) {
        listingBoxes(
          section.list,
          "storefront-section-listing",
          section.boxes,
          checkedIds(section.boxes),
        );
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
      const visible = new Set(activeListings.map((listing) => listing.intent_id));
      if (listTruncated) {
        for (const id of loadedFeatured) {
          if (!visible.has(id) && !featured.includes(id)) featured.push(id);
        }
      }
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
        const aboutText: LocalTextSave = { lang: lang.value, text: about.value };
        const translations = readTranslations(aboutTranslations, lang.value);
        if (translations) aboutText.translations = translations;
        params.about = aboutText;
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
    aboutTranslationsHost,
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
    refreshListings,
    activeListings: () => activeListings,
  };
}
