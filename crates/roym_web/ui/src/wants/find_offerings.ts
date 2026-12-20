// The "Find offerings" action on one want: shows the privacy notice, calls
// exchange.find-for-want, and draws the hits with the exchange hit cards.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import type { MergedHit, RefusedHit } from "../exchanges/search";
import { renderHitCard } from "../screens/exchanges";

interface FindForWantReply {
  run_id: string;
  outcomes?: Array<{ truncated?: boolean }>;
  hits?: MergedHit[];
  hits_truncated?: boolean;
  refused?: RefusedHit[];
  refused_truncated?: boolean;
}

export function buildFindOfferings(intentId: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "want-find-offerings";
  const button = text("button", t("want-find-button"), "button want-find-button") as HTMLButtonElement;
  const notice = text("p", t("want-find-notice"), "find-offerings-notice");
  notice.hidden = true;
  const out = document.createElement("div");
  out.className = "find-offerings-results";
  button.onclick = async () => {
    notice.hidden = false;
    button.disabled = true;
    out.replaceChildren(text("p", t("exchanges-searching"), "find-offerings-progress"));
    try {
      const res = await call<FindForWantReply>("exchange.find-for-want", { intent_id: intentId });
      out.replaceChildren();
      const hits = res.hits ?? [];
      if (hits.length === 0) {
        out.appendChild(text("p", t("want-find-none"), "find-offerings-none"));
      }
      for (const hit of hits) {
        out.appendChild(renderHitCard(hit, res.run_id));
      }
      const cut = (res.outcomes ?? []).some((outcome) => outcome.truncated === true) ||
        res.hits_truncated === true;
      if (cut) {
        out.appendChild(text("p", t("exchanges-truncated"), "find-offerings-truncated"));
      }
    } catch (err) {
      out.replaceChildren(
        text("p", t("want-find-failed", { detail: errText(err) }), "find-offerings-error"),
      );
    } finally {
      button.disabled = false;
    }
  };
  wrap.append(button, notice, out);
  return wrap;
}
