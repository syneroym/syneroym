// The title, summary and description of one want, drawn through the same
// signed-text hook point as an offering's text.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { langAttr } from "../i18n/text_lang";
import { recordText, textFields, type TextVersion } from "../records/record_text";

export interface WantTextInput {
  intent_id: string;
  lang?: string;
  title?: string;
  summary?: string;
  translations?: Array<{
    lang: string;
    title?: string | null;
    summary?: string | null;
  }>;
  want?: {
    description?: { lang?: string; text?: string } | string;
  } | null;
  description?: { lang?: string; text?: string } | string;
}

export interface WantTextFields {
  title: string;
  summary: string;
  description: string;
}

function textValue(value: { text?: string } | string | undefined): string {
  if (typeof value === "string") return value;
  return value?.text ?? "";
}

export function wantTextVersions(want: WantTextInput): TextVersion<WantTextFields>[] {
  const description = textValue(want.want?.description ?? want.description);
  return [
    {
      lang: want.lang ?? "",
      fields: {
        title: want.title ?? "",
        summary: want.summary ?? "",
        description,
      },
      byAuthor: false,
    },
    ...(want.translations ?? []).map((tr) => ({
      lang: tr.lang,
      fields: {
        title: tr.title ?? "",
        summary: tr.summary ?? "",
        description,
      },
      byAuthor: true,
    })),
  ];
}

/// Draws the want's title, summary and description into `host`.
export function drawWantText(
  host: HTMLElement,
  want: WantTextInput,
  versions: TextVersion<WantTextFields>[] = wantTextVersions(want),
): void {
  recordText(
    host,
    versions,
    (version) => {
      const title = text(
        "div",
        version.fields.title || t("wants-untitled"),
        "want-text-title",
      );
      if (version.fields.title) title.setAttribute("lang", langAttr(version.lang));
      const summary = text("div", version.fields.summary, "want-text-summary");
      summary.setAttribute("lang", langAttr(version.lang));
      const description = text(
        "div",
        version.fields.description,
        "want-text-description",
      );
      description.setAttribute("lang", langAttr(version.lang));
      return [title, summary, description];
    },
    textFields<WantTextFields>(["title", "summary", "description"]),
    `want:${want.intent_id}`,
  );
}
