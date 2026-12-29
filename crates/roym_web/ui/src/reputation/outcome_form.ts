// The forms that publish how a deal ended and that take a record back. The text
// of the publish form says what becomes public before anything is signed.

import { checkbox, codeOptions, field, select, text } from "../dom";
import { t } from "../i18n/i18n";
import { call } from "../rpc";
import { formBox, hasPromise, ownerWarning, sendButtons } from "./form_parts";
import type { OutcomeCommitment } from "./outcome_slot";
import { WITHDRAWAL_WORDS } from "./record_words";
import type { OutcomeWriteOutput, ReadRecord } from "./types";

export interface PublishInput {
  agreement: string;
  homeExchange: string;
  otherDid: string;
  commitments: OutcomeCommitment[];
  /// The commitments that a record made now may list as not received.
  mayList: string[];
  /// What a commitment is called, by its id.
  nameOf: (commitmentId: string) => string;
  /// This node's own record as the exchange holds it, when it was read.
  previous?: ReadRecord;
  /// The id of the record the exchange holds, when this node knows of one.
  publishedId?: string | null;
  /// The person can still write an opinion, and has written none.
  opinionFirst: boolean;
  onSent: (answer: OutcomeWriteOutput) => void;
}

function aboutText(commitments: OutcomeCommitment[]): HTMLElement[] {
  return [
    t("outcome-form-content"),
    hasPromise(commitments) ? t("outcome-form-promise") : t("outcome-form-no-price"),
    t("outcome-form-public"),
    t("outcome-form-report"),
    t("outcome-form-ticked"),
  ].map((line) => text("p", line, "outcome-form-about"));
}

/// The boxes of the new record. A new record replaces the whole old one, so it
/// starts with the ticks of the record that is public now.
function notReceivedBoxes(input: PublishInput) {
  const listed = new Set(input.previous?.not_received ?? []);
  const box = document.createElement("div");
  box.className = "outcome-boxes";
  if (input.publishedId && !input.previous) {
    box.appendChild(text("p", t("outcome-form-unreadable"), "outcome-form-unreadable"));
  }
  const boxes = input.mayList.map((id) => {
    const row = checkbox(`${input.nameOf(id)}: ${t("outcome-form-not-received")}`, listed.has(id));
    box.appendChild(row.wrap);
    return { id, box: row.box };
  });
  for (const id of listed) {
    if (input.mayList.includes(id)) continue;
    const line = t("outcome-form-cannot-keep", { name: input.nameOf(id) });
    box.appendChild(text("p", line, "outcome-form-cannot-keep"));
  }
  if (input.opinionFirst) box.append(...opinionFirstHint(boxes.map((b) => b.box)));
  return { box, ticked: () => boxes.filter((b) => b.box.checked).map((b) => b.id) };
}

/// A record is public at once and an opinion is not, so a person who ticks a
/// box is told that they can write their opinion first.
function opinionFirstHint(boxes: HTMLInputElement[]): HTMLElement[] {
  if (boxes.length === 0) return [];
  const hint = text("p", t("outcome-form-opinion-first"), "outcome-form-opinion-first");
  const show = () => {
    hint.hidden = !boxes.some((box) => box.checked);
  };
  for (const box of boxes) box.addEventListener("change", show);
  show();
  return [hint];
}

export function publishForm(input: PublishInput): HTMLElement {
  const choices = notReceivedBoxes(input);
  const form = formBox(
    "outcome-publish-form",
    ...aboutText(input.commitments),
    ownerWarning(input.homeExchange, input.otherDid),
    choices.box,
  );
  form.appendChild(
    sendButtons({
      form,
      label: t("outcome-publish-confirm"),
      send: () =>
        call<OutcomeWriteOutput>("transaction.publish-outcome", {
          agreement: input.agreement,
          not_received: choices.ticked(),
        }),
      onSent: input.onSent,
    }),
  );
  return form;
}

/// The form that takes a record or an opinion back. `about` says what happens.
export function withdrawForm(
  agreement: string,
  onSent: (answer: OutcomeWriteOutput) => void,
  target: "evidence" | "opinion" = "evidence",
  about: string = t("outcome-withdraw-about"),
): HTMLElement {
  const prefix = target === "evidence" ? "outcome" : "opinion";
  const labels = select(codeOptions(WITHDRAWAL_WORDS, [...WITHDRAWAL_WORDS.keys()]));
  labels.className = `${prefix}-withdraw-label`;
  const form = formBox(
    `${prefix}-withdraw-form`,
    text("p", about, "outcome-form-about"),
    field(t("outcome-withdraw-label"), labels),
  );
  form.appendChild(
    sendButtons({
      form,
      label: t("outcome-withdraw-confirm"),
      send: () =>
        call<OutcomeWriteOutput>("transaction.withdraw", {
          agreement,
          target,
          label: labels.value,
        }),
      onSent,
    }),
  );
  return form;
}
