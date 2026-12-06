// One offering's title and summary, drawn the same way on a result card and on
// the offering page. Both are signed text, so both go through `recordText`
// under the one offering hook point.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { langAttr } from "../i18n/text_lang";
import { recordText, textFields, type TextVersion } from "../records/record_text";
import type { Payload } from "./payload";

interface OfferingText {
  title: string;
  summary: string;
}

/// `card` draws a result card's `div`s; `page` draws the page's `h2` and `p`.
export function drawOfferingText(
  host: HTMLElement,
  payload: Payload,
  tag: "card" | "page",
): void {
  const versions: TextVersion<OfferingText>[] = [
    {
      lang: payload.lang,
      fields: { title: payload.title, summary: payload.summary },
      byAuthor: false,
    },
    ...(payload.translations ?? []).map((tr) => ({
      lang: tr.lang,
      fields: { title: tr.title ?? "", summary: tr.summary ?? "" },
      byAuthor: true,
    })),
  ];
  const titleTag = tag === "card" ? "div" : "h2";
  const summaryTag = tag === "card" ? "div" : "p";
  const prefix = tag === "card" ? "shop-result" : "shop-offering";
  recordText(
    host,
    versions,
    (version) => {
      const title = text(
        titleTag,
        version.fields.title || t("directory-untitled"),
        `${prefix}-title`,
      );
      if (version.fields.title) title.setAttribute("lang", langAttr(version.lang));
      const summary = text(summaryTag, version.fields.summary, `${prefix}-summary`);
      summary.setAttribute("lang", langAttr(version.lang));
      return [title, summary];
    },
    textFields<OfferingText>(["title", "summary"]),
    `offering:${payload.intent_id}`,
  );
}
