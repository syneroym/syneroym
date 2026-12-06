/// The editor's images block: "Add image", one row per picture with its
/// thumbnail, a short description, and "Remove". A picture is uploaded as
/// soon as it is picked, because the node makes the reference the offering
/// signs.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { prepareImage, ImagePrepareError } from "../images/prepare";
import { uploadImage, type ImageReference } from "../images/upload";

/// The most images one offering names.
export const MAX_IMAGES = 8;

/// One image as the offering signs it.
export interface ListingImage extends ImageReference {
  alt: string;
  lang?: string;
}

interface Row {
  image: ListingImage;
  element: HTMLElement;
  alt: HTMLInputElement;
  thumbnail: HTMLImageElement;
}

export interface ImagesSection {
  element: HTMLElement;
  /// The references the form saves, with the alt text each row holds.
  references(): ListingImage[];
  /// Adds an already-uploaded picture. Answers false when the limit is met.
  add(image: ListingImage, preview?: string): boolean;
  /// Fills the block from a stored offering.
  set(images: ListingImage[]): void;
}

/// The message for a refused upload.
function uploadErrorText(err: unknown): string {
  if (err instanceof ImagePrepareError) {
    return err.reason === "too-large" ? t("listing-error-image-too-large") : t("listing-image-unreadable");
  }
  return errText(err);
}

export function imagesSection(language: () => string): ImagesSection {
  const element = document.createElement("div");
  element.className = "listing-images";
  element.appendChild(text("h4", t("listing-images-heading")));

  const rows: Row[] = [];
  const list = document.createElement("div");
  list.className = "listing-image-list";
  const status = text("p", "", "listing-image-status");
  const addButton = text("button", t("listing-image-add"), "button listing-image-add-btn") as HTMLButtonElement;
  addButton.type = "button";
  const picker = document.createElement("input");
  picker.type = "file";
  picker.accept = "image/jpeg,image/png,image/webp";
  picker.className = "listing-image-file";
  picker.hidden = true;

  function refreshAddButton() {
    addButton.disabled = rows.length >= MAX_IMAGES;
    if (rows.length >= MAX_IMAGES) status.textContent = t("listing-image-too-many");
  }

  function remove(row: Row) {
    const at = rows.indexOf(row);
    if (at === -1) return;
    rows.splice(at, 1);
    row.element.remove();
    status.textContent = "";
    refreshAddButton();
  }

  function buildRow(image: ListingImage, preview?: string): Row {
    const elementRow = document.createElement("div");
    elementRow.className = "listing-image-row";
    const thumbnail = document.createElement("img");
    thumbnail.className = "listing-image-thumb";
    thumbnail.alt = image.alt;
    const alt = document.createElement("input");
    alt.type = "text";
    alt.className = "listing-image-alt";
    alt.placeholder = t("listing-image-alt");
    alt.value = image.alt;
    alt.oninput = () => {
      image.alt = alt.value;
      thumbnail.alt = alt.value;
    };
    const removeButton = text(
      "button",
      t("listing-image-remove"),
      "button listing-image-remove-btn",
    ) as HTMLButtonElement;
    removeButton.type = "button";
    const row: Row = { image, element: elementRow, alt, thumbnail };
    removeButton.onclick = () => remove(row);
    elementRow.append(thumbnail, alt, removeButton);
    if (preview) thumbnail.src = preview;
    return row;
  }

  function add(image: ListingImage, preview?: string): boolean {
    if (rows.length >= MAX_IMAGES) {
      status.textContent = t("listing-image-too-many");
      return false;
    }
    image.lang = image.alt ? language() : undefined;
    const row = buildRow(image, preview);
    rows.push(row);
    list.appendChild(row.element);
    status.textContent = "";
    refreshAddButton();
    return true;
  }

  function set(images: ListingImage[]) {
    rows.splice(0).forEach((row) => row.element.remove());
    for (const image of images) add({ ...image, alt: image.alt ?? "" });
  }

  addButton.onclick = () => {
    status.textContent = "";
    picker.click();
  };

  picker.onchange = async () => {
    const file = picker.files?.[0];
    picker.value = "";
    if (!file || rows.length >= MAX_IMAGES) return;
    addButton.disabled = true;
    status.textContent = t("listing-image-uploading");
    try {
      const prepared = await prepareImage(file);
      const reference = await uploadImage(call, prepared.image, prepared.thumbnail);
      if (!add({ ...reference, alt: "" }, prepared.preview)) return;
    } catch (err) {
      status.textContent = uploadErrorText(err);
    }
    refreshAddButton();
  };

  element.append(list, status, addButton, picker);

  return {
    element,
    references: () =>
      rows.map((row) => ({ ...row.image, alt: row.alt.value, lang: row.alt.value ? language() : undefined })),
    add,
    set,
  };
}
