// The form that answers the other party's published record.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { formBox, hasPromise, sendButtons, textEntry } from "./form_parts";
import type { OutcomeInput } from "./outcome_slot";
import type { OutcomeWriteOutput } from "./types";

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
  const words = textEntry("outcome-response", {
    text: t("outcome-answer-text"),
    language: t("outcome-answer-language"),
  });
  const form = formBox("outcome-response-form", ...aboutText(deal), ...words.nodes);
  form.appendChild(
    sendButtons({
      form,
      label: t("outcome-answer-send"),
      send: () =>
        call<OutcomeWriteOutput>("transaction.respond", {
          agreement: deal.agreement,
          target: "evidence",
          author_did: otherDid,
          text: { lang: words.lang(), text: words.value() },
        }),
      onSent,
    }),
  );
  words.watch(form);
  return form;
}
