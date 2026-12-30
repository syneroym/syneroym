// The forms that write, change, answer and delete an opinion. Each one says who
// will read it before anything is signed.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { formBox, ownerWarning, sendButtons, textEntry } from "./form_parts";
import { RATINGS, ratingWords } from "./opinion_words";
import type { OutcomeInput } from "./outcome_slot";
import type { OpinionWords, OutcomeWriteOutput } from "./types";

export interface OpinionFormInput {
  deal: OutcomeInput;
  /// The other party, as the person knows them.
  name: string;
  otherDid: string;
  /// Absent for a deal with no home exchange.
  homeExchange?: string;
  /// What the form starts with, when it changes an opinion.
  previous?: OpinionWords;
  /// The other party can read the opinion, so its rating can only go up.
  revealed: boolean;
  onSent: (answer: OutcomeWriteOutput) => void;
}

/// The ratings that a change may have. After the reveal a rating only goes up,
/// and no rating only becomes the best one.
export function allowedRatings(
  current: number | null | undefined,
  revealed: boolean,
): Array<number | null> {
  if (!revealed) return [...RATINGS, null];
  if (current === null || current === undefined) return [null, 2];
  return RATINGS.filter((rating) => rating >= current);
}

/// The four choices of rating, or the ones a change may make. `picked` is
/// chosen when it is one of them.
function ratingBox(input: OpinionFormInput, picked: number | null): HTMLElement {
  const allowed = allowedRatings(input.previous?.rating, input.revealed);
  const chosen = allowed.includes(picked) ? picked : allowed[0];
  const box = document.createElement("fieldset");
  box.className = "opinion-rating";
  box.appendChild(text("legend", t("opinion-rating-label")));
  for (const rating of allowed) {
    const radio = document.createElement("input");
    radio.type = "radio";
    radio.name = `opinion-rating-${input.deal.agreement}`;
    radio.value = rating === null ? "" : String(rating);
    radio.checked = rating === chosen;
    const row = document.createElement("label");
    row.className = "opinion-rating-choice";
    row.append(radio, text("span", ratingWords(rating)));
    box.appendChild(row);
  }
  return box;
}

function pickedRating(form: HTMLElement): number | null {
  const value = form.querySelector<HTMLInputElement>(".opinion-rating input:checked")?.value;
  return value === undefined || value === "" ? null : Number(value);
}

/// Who reads what is written here, and when.
function aboutLines(input: OpinionFormInput): HTMLElement[] {
  const lines: string[] = [];
  if (!input.homeExchange) {
    lines.push(t("opinion-form-kept"));
  } else {
    if (!input.previous) lines.push(t("opinion-form-who", { name: input.name }));
    else if (!input.revealed) lines.push(t("opinion-form-change-sealed", { name: input.name }));
    else lines.push(t("opinion-form-change-revealed", { name: input.name }));
    lines.push(t("opinion-form-chat"));
  }
  return lines.map((line) => text("p", line, "outcome-form-about"));
}

export function opinionForm(input: OpinionFormInput): HTMLElement {
  const words = textEntry(
    "opinion",
    { text: t("opinion-text-label"), language: t("opinion-language-label") },
    input.previous?.text,
  );
  const warning = input.homeExchange
    ? [ownerWarning(input.homeExchange, input.otherDid)]
    : [];
  const form = formBox("opinion-write-form", ...aboutLines(input), ...warning);
  form.dataset.revealed = String(input.revealed);
  if (input.previous) form.dataset.change = "true";
  form.append(ratingBox(input, input.previous?.rating ?? null), ...words.nodes);
  form.appendChild(
    sendButtons({
      form,
      label: input.homeExchange ? t("opinion-send") : t("opinion-keep"),
      send: () =>
        call<OutcomeWriteOutput>("transaction.write-opinion", {
          agreement: input.deal.agreement,
          rating: pickedRating(form),
          text: { lang: words.lang(), text: words.value() },
          ...(input.previous?.step ? { step: input.previous.step } : {}),
        }),
      onSent: input.onSent,
    }),
  );
  words.watch(form);
  return form;
}

/// Brings an open form to what a new read of the exchange said. The words that
/// the person typed stay, and so does their rating when it is still allowed.
/// `off` says why the form can send nothing, and stands in place of its first
/// lines.
export function updateOpinionForm(
  form: HTMLElement,
  input: OpinionFormInput,
  off?: string,
): void {
  const about =
    off === undefined ? aboutLines(input) : [text("p", off, "outcome-form-about")];
  for (const old of form.querySelectorAll(":scope > .outcome-form-about")) old.remove();
  form.prepend(...about);
  if (off !== undefined || form.dataset.revealed === String(input.revealed)) return;
  form.dataset.revealed = String(input.revealed);
  form.querySelector(".opinion-rating")?.replaceWith(ratingBox(input, pickedRating(form)));
}

/// The answer to the other party's opinion. It holds words only.
export function opinionAnswerForm(
  deal: OutcomeInput,
  otherDid: string,
  onSent: (answer: OutcomeWriteOutput) => void,
): HTMLElement {
  const words = textEntry("opinion-answer", {
    text: t("outcome-answer-text"),
    language: t("outcome-answer-language"),
  });
  const about = text("p", t("opinion-answer-about"), "outcome-form-about");
  const form = formBox("opinion-answer-form", about, ...words.nodes);
  form.appendChild(
    sendButtons({
      form,
      label: t("outcome-answer-send"),
      send: () =>
        call<OutcomeWriteOutput>("transaction.respond", {
          agreement: deal.agreement,
          target: "opinion",
          author_did: otherDid,
          text: { lang: words.lang(), text: words.value() },
        }),
      onSent,
    }),
  );
  words.watch(form);
  return form;
}

/// Removes an opinion that only this node has.
export function opinionDeleteForm(agreement: string, onDeleted: () => void): HTMLElement {
  const form = formBox(
    "opinion-delete-form",
    text("p", t("opinion-delete-about"), "outcome-form-about"),
  );
  form.appendChild(
    sendButtons({
      form,
      label: t("opinion-delete-confirm"),
      send: () => call("transaction.delete-opinion", { agreement }),
      onSent: onDeleted,
    }),
  );
  return form;
}
