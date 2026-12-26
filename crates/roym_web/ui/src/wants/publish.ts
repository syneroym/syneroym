// Publishing one want to the ticked exchange sources.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { publishRefusalWords } from "../exchanges/membership";
import { errText } from "../dom";
import { call } from "../rpc";
import { renderFirstMatches } from "./find_offerings";
import { showPassedOnTo } from "./friends_line";

interface SourceRow {
  did: string;
  label: string;
}

export function buildWantPublish(
  intentId: string,
  onPublished?: () => Promise<void>,
  firstMatchesHost?: HTMLElement,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = "want-publish";
  wrap.appendChild(text("h4", t("want-publish-heading")));
  const list = document.createElement("div");
  list.className = "want-publish-sources";
  wrap.appendChild(list);
  const status = text("p", "", "want-publish-status");
  const button = text("button", t("want-publish-submit"), "button want-publish-submit") as HTMLButtonElement;
  const localFirstMatches = document.createElement("div");
  localFirstMatches.className = "want-first-matches-local";
  wrap.append(button, status);
  if (!firstMatchesHost) wrap.appendChild(localFirstMatches);

  const boxes: Array<{ box: HTMLInputElement; did: string }> = [];
  void (async () => {
    try {
      const res = await call<{ sources: SourceRow[] }>("exchange.sources");
      const sources = res.sources ?? [];
      if (sources.length === 0) {
        list.appendChild(text("p", t("want-publish-none"), "want-publish-none"));
        return;
      }
      const rows: Array<{ did: string; row: HTMLElement }> = [];
      for (const source of sources) {
        const label = document.createElement("label");
        label.className = "checkbox-field want-publish-source-row";
        const box = document.createElement("input");
        box.type = "checkbox";
        box.className = "want-publish-source";
        box.value = source.did;
        label.append(box, text("span", source.label || source.did));
        list.appendChild(label);
        boxes.push({ box, did: source.did });
        rows.push({ did: source.did, row: label });
      }
      await showPassedOnTo(intentId, rows);
    } catch (err) {
      status.textContent = t("want-publish-failed", { detail: errText(err) });
    }
  })();

  button.onclick = async () => {
    const chosen = boxes.filter((entry) => entry.box.checked);
    if (chosen.length === 0) {
      status.textContent = t("want-publish-none-ticked");
      return;
    }
    button.disabled = true;
    status.textContent = "";
    let published = 0;
    const failures: string[] = [];
    const firstHost = firstMatchesHost ?? localFirstMatches;
    firstHost.replaceChildren();
    for (const entry of chosen) {
      try {
        await call("exchange.publish-to-source", { source: entry.did, intent_id: intentId });
        published += 1;
      } catch (err) {
        failures.push(publishRefusalWords(err, errText(err)));
      }
    }
    if (failures.length === 0) {
      status.textContent = t("want-published", { count: String(published) });
    } else {
      status.textContent = t("want-publish-failed", { detail: failures.join(" ") });
    }
    if (published > 0) {
      await renderFirstMatches(intentId, firstHost);
    }
    button.disabled = false;
    await onPublished?.();
  };
  return wrap;
}
