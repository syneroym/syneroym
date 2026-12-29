// What the forms of the outcome part share: the buttons that send a signed
// record and show why it was refused.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import type { OutcomeCommitment } from "./outcome_slot";
import { writeErrorWords } from "./outcome_words";
import type { OutcomeWriteOutput } from "./types";

export function button(label: string, className: string, onClick: () => void): HTMLButtonElement {
  const el = text("button", label, `button ${className}`) as HTMLButtonElement;
  el.type = "button";
  el.onclick = onClick;
  return el;
}

/// Whether a record of the deal can carry an EEP. An EEP version has no hidden
/// field, so a record that holds one shows its amount and its holder.
export function hasPromise(commitments: OutcomeCommitment[]): boolean {
  return commitments.some((c) => c.kind === "eep-issue" || c.kind === "eep-return");
}

export interface SendButtons {
  form: HTMLElement;
  label: string;
  /// Signs and queues the record. It throws what `call` throws.
  send: () => Promise<OutcomeWriteOutput>;
  onSent: (answer: OutcomeWriteOutput) => void;
}

/// The send and cancel buttons of a form, and the place for a refusal.
export function sendButtons(parts: SendButtons): HTMLElement {
  const box = document.createElement("div");
  box.className = "outcome-form-actions";
  const error = text("p", "", "error-text outcome-form-error");
  const send = button(parts.label, "outcome-send", () => {
    send.disabled = true;
    error.textContent = "";
    parts.send().then(
      (answer) => {
        // The form holds what the person typed, so it leaves only once the
        // node has taken the record.
        parts.form.remove();
        parts.onSent(answer);
      },
      (err: unknown) => {
        send.disabled = false;
        error.textContent = writeErrorWords(err);
      },
    );
  });
  const cancel = button(t("common-cancel"), "outcome-cancel", () => parts.form.remove());
  box.append(send, cancel, error);
  return box;
}

export function formBox(className: string, ...children: Node[]): HTMLElement {
  const form = document.createElement("div");
  form.className = `outcome-form ${className}`;
  form.append(...children);
  return form;
}
