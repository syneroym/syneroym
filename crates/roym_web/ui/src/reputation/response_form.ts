// The form that answers the other party's published record.

import { field, text } from "../dom";
import { currentLanguage, t } from "../i18n/i18n";
import { textLangSelect } from "../i18n/text_lang";
import { call } from "../rpc";
import { formBox, hasPromise, sendButtons } from "./form_parts";
import type { OutcomeInput } from "./outcome_slot";
import type { OutcomeWriteOutput } from "./types";

/// The limit is on bytes, so a text in a script with long characters holds
/// fewer of them.
export const MAX_ANSWER_BYTES = 2000;

/// What becomes public with the text, said before anything is signed.
function aboutText(deal: OutcomeInput): HTMLElement[] {
  const lines = [t("outcome-answer-about"), t("outcome-answer-records")];
  if (hasPromise(deal.commitments)) lines.push(t("outcome-form-promise"));
  return lines.map((line) => text("p", line, "outcome-form-about"));
}

export function answerForm(
  deal: OutcomeInput,
  otherDid: string,
  onSent: (answer: OutcomeWriteOutput) => void,
): HTMLElement {
  const input = document.createElement("textarea");
  input.className = "outcome-response-text";
  input.rows = 4;
  const language = textLangSelect("outcome-response-lang", currentLanguage());
  const count = text("p", "", "outcome-response-count");
  const size = () => new TextEncoder().encode(input.value).length;
  const show = () => {
    const bytes = size();
    count.textContent = t("outcome-answer-bytes", {
      bytes: String(bytes),
      max: String(MAX_ANSWER_BYTES),
    });
    count.classList.toggle("error-text", bytes > MAX_ANSWER_BYTES);
    const send = form.querySelector<HTMLButtonElement>(".outcome-send");
    if (send) send.disabled = bytes > MAX_ANSWER_BYTES || input.value.trim() === "";
  };
  const form = formBox(
    "outcome-response-form",
    ...aboutText(deal),
    field(t("outcome-answer-text"), input),
    field(t("outcome-answer-language"), language),
    count,
  );
  form.appendChild(
    sendButtons({
      form,
      label: t("outcome-answer-send"),
      send: () =>
        call<OutcomeWriteOutput>("transaction.respond", {
          agreement: deal.agreement,
          target: "evidence",
          author_did: otherDid,
          text: { lang: language.value, text: input.value.trim() },
        }),
      onSent,
    }),
  );
  input.addEventListener("input", show);
  show();
  return form;
}
