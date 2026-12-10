/// Renders an `eep` card: one signed earnest effort promise version.
///
/// Rules:
/// - Every value is textContent. No innerHTML, no style from data, no
///   attribute from data other than `lang`.
/// - No URL is fetched, prefetched, or navigated to.
/// - The promise is the standard sentence of the record version. A version
///   this build does not know is shown as such, never with a guessed text.

import { timeElement } from "../../i18n/format";
import { t } from "../../i18n/i18n";
import { labelled } from "../../dom";
import { formatMinor } from "../../money";

export interface EepCauseData {
  kind?: string;
}

export interface EepData {
  eep_id?: string;
  version?: number;
  status?: string;
  issuer_did?: string;
  holder_did?: string;
  currency?: string;
  face_value_minor?: number;
  expires_at_secs?: number;
  transferable?: boolean;
  cause?: EepCauseData;
}

function causeSentence(kind: string | undefined): string {
  switch (kind) {
    case "issued":
      return t("eep-cause-issued");
    case "returned":
      return t("eep-cause-returned");
    case "reinstated":
      return t("eep-cause-reinstated");
    case "split":
      return t("eep-cause-split");
    case "split-part":
      return t("eep-cause-split-part");
    default:
      return "";
  }
}

export function renderEep(data?: EepData): HTMLElement {
  const card = document.createElement("div");
  card.className = "card card-eep";

  const title = document.createElement("h3");
  title.textContent = t("eep-card-title");
  card.appendChild(title);

  // The sentence belongs to record version 1. A later version keeps its own
  // promise text this build cannot show.
  const promise = document.createElement("p");
  promise.className = "eep-sentence";
  if (data?.version === 1 || data?.version === undefined) {
    promise.textContent = t("eep-sentence-v1");
  } else {
    promise.textContent = t("eep-unknown-version", { version: data.version });
  }
  card.appendChild(promise);

  if (typeof data?.face_value_minor === "number") {
    const valueP = document.createElement("p");
    valueP.className = "eep-face-value";
    valueP.textContent = t("eep-face-value", {
      amount: formatMinor(data.face_value_minor, data.currency ?? ""),
    });
    card.appendChild(valueP);
  }

  if (data?.expires_at_secs !== undefined) {
    const expiryP = document.createElement("p");
    expiryP.className = "eep-expiry";
    labelled(expiryP, t("eep-expiry-label"), timeElement(data.expires_at_secs));
    card.appendChild(expiryP);
  }

  if (data?.version !== undefined) {
    const versionP = document.createElement("p");
    versionP.className = "eep-version";
    versionP.textContent = t("eep-version-line", { version: data.version });
    card.appendChild(versionP);
  }

  const cause = causeSentence(data?.cause?.kind);
  if (cause) {
    const causeP = document.createElement("p");
    causeP.className = "eep-cause";
    causeP.textContent = cause;
    card.appendChild(causeP);
  }

  if (data?.transferable === false) {
    const notTransferableP = document.createElement("p");
    notTransferableP.className = "eep-not-transferable";
    notTransferableP.textContent = t("eep-not-transferable");
    card.appendChild(notTransferableP);
  }
  return card;
}
