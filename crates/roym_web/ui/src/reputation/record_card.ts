// The drawing of one record about a deal, from the lines that name who signed
// what. The deal panel and the list of a person's records use the same card.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { langAttr } from "../i18n/text_lang";
import { recordText, textFields, type TextVersion } from "../records/record_text";
import { type Line, recordWords } from "./record_words";
import type { LocalText, ReadEvidenceItem } from "./types";

export interface RecordCardOptions {
  /// The name of the exchange the record was read from.
  source: string;
  /// What the person's own node knows a commitment is, when the card stands in
  /// their own deal.
  describe?: (commitmentId: string) => string | undefined;
  /// Reads this one record again, for a record that was not checked.
  onRead?: () => void;
}

function lineEl(line: Line): HTMLElement {
  return text("p", line.text, `evidence-record-line evidence-record-line-${line.kind}`);
}

export function commitmentEl(
  words: { id: string; heading: string; lines: Line[] },
  describe?: (id: string) => string | undefined,
): HTMLElement {
  const box = document.createElement("div");
  box.className = "evidence-record-commitment";
  box.appendChild(text("h5", words.heading, "evidence-record-heading"));
  const description = describe?.(words.id);
  if (description) {
    box.appendChild(text("p", description, "evidence-record-description"));
  }
  box.append(...words.lines.map(lineEl));
  return box;
}

/// A person's own signed words, with their language and the translate action.
/// `cardKey` names the record, so a redraw keeps the version that was shown.
export function signedText(words: LocalText, className: string, cardKey: string): HTMLElement {
  const box = document.createElement("div");
  box.className = className;
  const versions: TextVersion<{ text: string }>[] = [
    { lang: words.lang, fields: { text: words.text }, byAuthor: false },
  ];
  const draw = (v: TextVersion<{ text: string }>) => {
    const p = text("p", v.fields.text);
    p.setAttribute("lang", langAttr(v.lang));
    return [p];
  };
  recordText(box, versions, draw, textFields<{ text: string }>(["text"]), cardKey);
  return box;
}

export function recordCard(item: ReadEvidenceItem, options: RecordCardOptions): HTMLElement {
  const words = recordWords(item, options.source);
  const card = document.createElement("div");
  card.className = "evidence-record";
  card.dataset.recordId = item.record_id;
  card.append(...words.about.map(lineEl));
  card.append(...words.commitments.map((c) => commitmentEl(c, options.describe)));

  const answer = item.response?.state === "checked" ? item.response.content : undefined;
  if (words.answer.length > 0 || answer) {
    const box = document.createElement("div");
    box.className = "evidence-record-answer";
    if (answer) box.appendChild(text("h5", t("record-answer-heading")));
    box.append(...words.answer.map(lineEl));
    if (answer) {
      const key = `evidence:${item.response?.record_id ?? item.record_id}`;
      box.appendChild(signedText(answer.text, "evidence-record-answer-text", key));
    }
    card.appendChild(box);
  }

  if (words.about.some((line) => line.kind === "not-checked") && options.onRead) {
    const read = text("button", t("record-read-button"), "button evidence-record-read");
    (read as HTMLButtonElement).type = "button";
    read.onclick = options.onRead;
    card.appendChild(read);
  }
  return card;
}
