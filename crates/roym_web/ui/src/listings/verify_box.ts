/// The "verify a pasted offering" box, away from the rest of the listings
/// screen.

import { errText, text } from "../dom";
import { codeWord, messageId, t } from "../i18n/i18n";
import { call } from "../rpc";

const STATUS_LABELS = new Map<string, string>([
  ["active", messageId("listing-status-active")],
  ["draft", messageId("listing-status-draft")],
  ["withdrawn", messageId("listing-status-withdrawn")],
]);

export function buildVerifyBox(): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "listing-verify";
  wrap.appendChild(text("h3", t("listing-verify-heading")));

  const area = document.createElement("textarea");
  area.placeholder = t("listing-verify-placeholder");
  area.className = "verify-input";
  const btn = text("button", t("listing-verify-button"), "button verify-listing") as HTMLButtonElement;
  const out = document.createElement("div");
  out.className = "verify-result";

  btn.onclick = async () => {
    out.replaceChildren();
    try {
      JSON.parse(area.value);
    } catch {
      out.appendChild(text("p", t("listing-verify-bad-json")));
      return;
    }
    try {
      const res = await call<{
        verified: boolean;
        reason?: string;
        issuer?: string;
        conversation_address?: string;
        status?: string;
      }>("intent.verify", { envelope: area.value.trim() });
      if (res.verified) {
        out.appendChild(text("p", t("listing-verified"), "verify-ok"));
        out.appendChild(text("div", t("listing-verify-issuer", { issuer: res.issuer ?? "" })));
        out.appendChild(
          text("div", t("listing-verify-address", { address: res.conversation_address ?? "" })),
        );
        out.appendChild(
          text("div", t("listing-verify-status", { status: codeWord(STATUS_LABELS, res.status ?? "") })),
        );
      } else {
        out.appendChild(text("p", t("listing-not-verified"), "verify-bad"));
        out.appendChild(text("div", res.reason ?? ""));
      }
    } catch (err) {
      out.appendChild(text("p", t("listing-check-failed", { detail: errText(err) })));
    }
  };

  wrap.append(area, btn, out);
  return wrap;
}
