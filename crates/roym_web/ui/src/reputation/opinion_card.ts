// The drawing of one opinion: its author's membership, rating and words, the
// labels, the version that stood before, the answer and the taking back. The
// deal panel and the list of a person's records use the same card.

import { text } from "../dom";
import { labelWords } from "../exchanges/membership";
import { formatUtcDate } from "../i18n/format";
import { codeWord, t } from "../i18n/i18n";
import { ratingWords, writingLabelWords } from "./opinion_words";
import { signedText } from "./record_card";
import { dealLines, formedOn, WITHDRAWAL_WORDS } from "./record_words";
import type { OpinionWords, ReadOpinion, ReadOpinionItem } from "./types";

export interface OpinionCardOptions {
  /// Whose opinion it is, as the place that draws it names it.
  title: string;
  /// The name of the exchange it was read from.
  source: string;
  /// Reads this one opinion again, for an opinion that was not checked.
  onRead?: () => void;
}

const line = (kind: string, words: string) =>
  text("p", words, `opinion-card-line opinion-card-${kind}`);

/// A person's rating and words as they wrote them, when the exchange has not
/// given them back.
export function ownWords(words: OpinionWords, recordId: string): HTMLElement {
  const box = document.createElement("div");
  box.className = "opinion-own-words";
  box.append(
    text("h5", t("opinion-your-words")),
    line("rating", t("opinion-card-rating", { rating: ratingWords(words.rating) })),
    signedText(words.text, "opinion-card-text", `opinion:${recordId}`),
  );
  return box;
}

function ratingAndText(
  content: { rating?: number | null; text: { lang: string; text: string } },
  recordId: string,
): HTMLElement[] {
  return [
    line("rating", t("opinion-card-rating", { rating: ratingWords(content.rating) })),
    signedText(content.text, "opinion-card-text", `opinion:${recordId}`),
  ];
}

/// The version that stood when both parties could first read the opinion.
function earlierEls(item: ReadOpinionItem): HTMLElement[] {
  const first = item.first;
  if (!first) return [];
  const box = document.createElement("div");
  box.className = "opinion-card-first";
  box.appendChild(text("h6", t("opinion-first-version")));
  if (first.state === "failed") {
    box.appendChild(line("failed", t("opinion-failed-check", { code: first.code ?? "" })));
  } else if (first.content) {
    box.append(...ratingAndText(first.content, first.record_id));
  } else {
    box.appendChild(line("not-checked", t("opinion-not-checked")));
  }
  return [line("revised", t("opinion-revised")), box];
}

function withdrawalEls(item: ReadOpinionItem): HTMLElement[] {
  const taken = item.withdrawal;
  if (!taken) return [];
  if (taken.removed_at_secs !== undefined) {
    const date = formatUtcDate(taken.removed_at_secs);
    return [line("removed", t("record-removed", { what: "withdrawal", date }))];
  }
  if (taken.state === "failed") {
    const code = taken.code ?? "";
    return [line("failed", t("record-failed-check", { what: "withdrawal", code }))];
  }
  if (taken.state !== "checked" || !taken.content) return [];
  const label = codeWord(WITHDRAWAL_WORDS, taken.content);
  const date = formatUtcDate(taken.received_at_secs);
  return [line("withdrawn", t("record-withdrawn", { label, date }))];
}

function answerEls(item: ReadOpinionItem, source: string): HTMLElement[] {
  const response = item.response;
  if (!response) return [];
  if (response.removed_at_secs !== undefined) {
    const date = formatUtcDate(response.removed_at_secs);
    return [line("removed", t("record-removed", { what: "answer", date }))];
  }
  if (response.state === "failed") {
    const code = response.code ?? "";
    return [line("failed", t("record-failed-check", { what: "answer", code }))];
  }
  if (response.state === "not-checked") {
    return [line("answer-unread", t("record-answer-unread", { name: source }))];
  }
  if (!response.content) return [];
  const box = document.createElement("div");
  box.className = "opinion-card-answer";
  box.append(
    text("h6", t("record-answer-heading")),
    signedText(response.content.text, "opinion-card-answer-text", `opinion:${response.record_id}`),
  );
  if (response.for_record_id !== item.record_id) {
    box.appendChild(line("earlier-version", t("opinion-answer-earlier")));
  }
  return [box];
}

/// The lines of an opinion that was not checked, or that cannot be shown.
function unshownEls(item: ReadOpinionItem, options: OpinionCardOptions): HTMLElement[] {
  const { onRead, source } = options;
  if (item.removed_at_secs !== undefined) {
    const date = formatUtcDate(item.removed_at_secs);
    const gone = line("removed", t("opinion-removed", { date }));
    return [gone, ...answerEls(item, source), ...withdrawalEls(item)];
  }
  if (item.state === "failed") {
    return [line("failed", t("opinion-failed-check", { code: item.code ?? "" }))];
  }
  const out: HTMLElement[] = [line("not-checked", t("opinion-not-checked"))];
  if (onRead) {
    const read = text("button", t("opinion-read-button"), "button opinion-card-read");
    (read as HTMLButtonElement).type = "button";
    read.onclick = onRead;
    out.push(read);
  }
  return out;
}

/// How old the opinion is: when its deal was made, and when it first arrived.
function dateEls(item: ReadOpinionItem, content: ReadOpinion): HTMLElement[] {
  const formed = formedOn(content.view);
  if (formed === undefined) return [];
  const deal = formatUtcDate(formed);
  const date = formatUtcDate(item.first_received_at_secs);
  return [line("dates", t("opinion-card-dates", { deal, date }))];
}

function bodyEls(item: ReadOpinionItem, options: OpinionCardOptions): HTMLElement[] {
  const content = item.opinion;
  if (item.removed_at_secs !== undefined || item.state !== "checked" || !content) {
    return unshownEls(item, options);
  }
  const label = item.label ? [line("label", writingLabelWords(item.label))] : [];
  return [
    line("membership", labelWords(item.membership, options.source)),
    ...dateEls(item, content),
    ...dealLines(content.view).map((words) => line(words.kind, words.text)),
    ...ratingAndText(content, item.record_id),
    ...label,
    ...earlierEls(item),
    ...withdrawalEls(item),
    ...answerEls(item, options.source),
  ];
}

export function opinionCard(item: ReadOpinionItem, options: OpinionCardOptions): HTMLElement {
  const card = document.createElement("div");
  card.className = "opinion-card";
  card.dataset.recordId = item.record_id;
  card.append(text("h5", options.title), ...bodyEls(item, options));
  return card;
}
