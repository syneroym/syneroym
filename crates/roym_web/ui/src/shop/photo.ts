// A picture on a shop screen. Bytes come from the owner's node only after a
// tap, and only a joined picture that hashes to the signed value is shown.

import { text } from "../dom";
import { MAX_THUMB_BYTES, readImage, shopPart } from "../images/read";
import { t } from "../i18n/i18n";

export function inlinePicture(url: string, alt: string): HTMLImageElement {
  const image = document.createElement("img");
  image.className = "shop-picture";
  image.src = url;
  image.alt = alt;
  return image;
}

export function photoButton(
  shopAddress: string,
  hash: string,
  alt: string,
  full?: { bytes: number; mediaType: string },
): HTMLElement {
  const box = document.createElement("div");
  box.className = "shop-photo";
  const button = text("button", t("shop-show-photo"), "button shop-show-photo") as HTMLButtonElement;
  button.onclick = async () => {
    button.disabled = true;
    const url = await readImage(shopPart(shopAddress, hash), {
      hash,
      expectedBytes: full?.bytes ?? MAX_THUMB_BYTES,
      mediaType: full?.mediaType ?? "image/jpeg",
      exactBytes: full !== undefined,
    });
    if (url === null) {
      button.replaceWith(text("p", t("shop-photo-unavailable"), "shop-photo-error"));
      return;
    }
    button.replaceWith(inlinePicture(url, alt));
  };
  box.appendChild(button);
  return box;
}
