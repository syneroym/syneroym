// A deal or an opinion that a contact showed. It is their own word, so it has no
// membership line and no day on which an exchange got it.

import { text } from "../dom";
import { formatUtcDate } from "../i18n/format";
import { t } from "../i18n/i18n";
import { ratingWords } from "../reputation/opinion_words";
import { commitmentEl, signedText } from "../reputation/record_card";
import {
  dealLines,
  formedOn,
  giverOf,
  kindWords,
  viewCommitments,
} from "../reputation/record_words";
import type { PresentationView } from "../reputation/types";
import type { AnswerContent } from "./types";

export interface AnswerCardInput {
  content: AnswerContent;
  contactDid: string;
  /// The name the person gave the contact.
  name: string;
  /// Names this card among the others, so a redraw keeps a translation.
  key: string;
}

const line = (kind: string, words: string) =>
  text("p", words, `contact-answer-line contact-answer-${kind}`);

function dealEls(view: PresentationView, input: AnswerCardInput): HTMLElement[] {
  const formed = formedOn(view);
  const date = formed === undefined ? t("date-invalid") : formatUtcDate(formed);
  const commitments = viewCommitments(view, (c, at) => {
    const who = giverOf(view, c) === input.contactDid ? "contact" : "other";
    const n = String(at + 1);
    return t("contact-answer-heading", { n, kind: kindWords(c), who, name: input.name });
  });
  const report = view.writer === "no-snapshot" ? [line("no-report", t("record-no-report"))] : [];
  return [
    line("made", t("contact-answer-deal-made", { date })),
    ...dealLines(view).map((words) => line(words.kind, words.text)),
    ...report,
    ...commitments.map((words) => commitmentEl(words)),
  ];
}

export function answerCard(input: AnswerCardInput): HTMLElement {
  const { content } = input;
  const card = document.createElement("div");
  card.className = "evidence-record contact-answer-card";
  if (content.kind === "opinion") {
    const date = formatUtcDate(content.written_at_secs);
    card.append(
      text("h5", t("contact-answer-opinion", { name: input.name })),
      line("rating", t("opinion-card-rating", { rating: ratingWords(content.rating) })),
      signedText(content.text, "contact-answer-text", input.key),
      line("written", t("contact-answer-written", { date })),
    );
  }
  card.append(...dealEls(content.view, input));
  return card;
}
