/// Pieces the listing editor and the shop panel both draw.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { RpcError, refusalCode } from "../rpc";

/// A refusal the listing form can explain in its own words. Every other
/// failure keeps the generic message and the service's detail.
export function listingErrorText(err: unknown): string {
  if (err instanceof RpcError) {
    const code = refusalCode(err);
    if (code === "price-required") return t("listing-error-price-required");
    if (code === "accepts-duplicate-kind") return t("listing-error-accepts-duplicate-kind");
    if (code === "intent-too-large") {
      const data = (err.data ?? {}) as { bytes?: unknown; max?: unknown };
      return t("listing-error-intent-too-large", {
        bytes: String(data.bytes ?? ""),
        max: String(data.max ?? ""),
      });
    }
    if (code === "shop-address-required") return t("listing-shop-address-required");
    if (code === "storage-full") return t("listing-error-storage-full");
    if (code === "image-type") return t("listing-error-image-type");
    if (code === "image-too-large") return t("listing-error-image-too-large");
    if (code === "image-metadata") return t("listing-error-image-metadata");
    if (code === "image-unknown") return t("listing-error-image-unknown");
    if (code === "attribute-value") return t("listing-error-attribute-value");
    if (code === "variant-price") return t("listing-error-variant-price");
    if (code === "storefront-name") return t("shop-error-name");
    if (code === "storefront-intent-unknown") return t("shop-error-intent-unknown");
    if (code === "link-unknown") return t("listing-error-link-unknown");
    if (code === "link-target") return t("listing-error-link-target");
    if (code === "links-too-many") return t("shop-link-too-many");
  }
  return errText(err);
}

/// A collapsed `<details>` block with an "included" checkbox in the summary.
/// `kind` keeps the CSS class; `label` is the text shown.
export function block(
  kind: string,
  label: string,
): { details: HTMLDetailsElement; enabled: HTMLInputElement; body: HTMLElement } {
  const details = document.createElement("details");
  details.className = `listing-block block-${kind}`;
  const summary = document.createElement("summary");
  const enabled = document.createElement("input");
  enabled.type = "checkbox";
  enabled.className = "block-enabled";
  enabled.onclick = (e) => e.stopPropagation();
  // Ticking "include this block" reveals its fields; unticking collapses them.
  enabled.onchange = () => {
    details.open = enabled.checked;
  };
  summary.append(enabled, text("span", label));
  details.appendChild(summary);
  const body = document.createElement("div");
  body.className = "block-body";
  details.appendChild(body);
  return { details, enabled, body };
}
