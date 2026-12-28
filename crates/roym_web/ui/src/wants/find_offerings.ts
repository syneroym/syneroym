// The "Find offerings" action on one want: shows the privacy notice before use,
// calls exchange.find-for-want, and draws the hits with the exchange hit cards.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import type { FriendRef, MergedHit, RefusedHit } from "../exchanges/search";
import { rememberFriends } from "../exchanges/exchange_names";
import { renderHitCard } from "../exchanges/hit_card";

interface FindForWantReply {
  run_id: string;
  outcomes?: Array<{ source: string; truncated?: boolean; friends?: FriendRef[] }>;
  hits?: MergedHit[];
  hits_truncated?: boolean;
  refused?: RefusedHit[];
  refused_truncated?: boolean;
}

async function runFindForWant(
  intentId: string,
  out: HTMLElement,
  publishedOnly: boolean,
): Promise<void> {
  out.replaceChildren(text("p", t("exchanges-searching"), "find-offerings-progress"));
  try {
    const params: Record<string, unknown> = { intent_id: intentId };
    if (publishedOnly) params.published_only = true;
    const res = await call<FindForWantReply>("exchange.find-for-want", params);
    out.replaceChildren();
    const hits = res.hits ?? [];
    if (hits.length === 0) {
      out.appendChild(text("p", t("want-find-none"), "find-offerings-none"));
    }
    rememberFriends(res.outcomes ?? []);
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
  }
}

export function buildFindOfferings(intentId: string): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "want-find-offerings";
  const button = text("button", t("want-find-button"), "button want-find-button") as HTMLButtonElement;
  const notice = text("p", t("want-find-notice"), "find-offerings-notice");
  const out = document.createElement("div");
  out.className = "find-offerings-results";
  button.onclick = async () => {
    button.disabled = true;
    await runFindForWant(intentId, out, false);
    button.disabled = false;
  };
  wrap.append(button, notice, out);
  return wrap;
}

export async function renderFirstMatches(intentId: string, host: HTMLElement): Promise<void> {
  host.replaceChildren(text("h4", t("want-first-matches-heading"), "first-matches-heading"));
  const out = text("div", "", "find-offerings-results first-matches-results");
  host.appendChild(out);
  await runFindForWant(intentId, out, true);
}
