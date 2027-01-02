// What the forms of the outcome part share: the buttons that send a signed
// record and show why it was refused, the box for a person's own words and the
// warning about who runs the exchange.

import { field, text } from "../dom";
import { currentLanguage, t } from "../i18n/i18n";
import { textLangSelect } from "../i18n/text_lang";
import { homeNoticeLines } from "./home_notice";
import type { OutcomeCommitment } from "./outcome_slot";
import { writeErrorWords } from "./outcome_words";
import type { LocalText } from "./types";

/// The limit of a signed text is on bytes, so a text in a script with long
/// characters holds fewer of them.
export const MAX_TEXT_BYTES = 2000;

export function button(label: string, className: string, onClick: () => void): HTMLButtonElement {
  const el = text("button", label, `button ${className}`) as HTMLButtonElement;
  el.type = "button";
  el.onclick = onClick;
  return el;
}

/// Whether a record of the deal can carry an EEP. An EEP version has no hidden
/// field, so a record that holds one shows its amount and its holder.
export function hasPromise(commitments: OutcomeCommitment[]): boolean {
  return commitments.some(
    (c) => c.kind === "eep-issue" || c.kind === "eep-return" || c.kind === "eep-transfer",
  );
}

export interface SendButtons<T> {
  form: HTMLElement;
  label: string;
  /// Signs and queues the record. It throws what `call` throws.
  send: () => Promise<T>;
  onSent: (answer: T) => void;
}

/// The send and cancel buttons of a form, and the place for a refusal.
export function sendButtons<T>(parts: SendButtons<T>): HTMLElement {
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

export interface TextEntry {
  nodes: HTMLElement[];
  value: () => string;
  lang: () => string;
  /// Keeps the send button of `form` off while the text does not fit. Call it
  /// after the buttons are in the form.
  watch: (form: HTMLElement) => void;
}

/// The box where a person writes their own words, with their language and the
/// count of bytes. `prefix` names its parts.
export function textEntry(
  prefix: string,
  labels: { text: string; language: string },
  start?: LocalText,
): TextEntry {
  const input = document.createElement("textarea");
  input.className = `${prefix}-text`;
  input.rows = 4;
  input.value = start?.text ?? "";
  const language = textLangSelect(`${prefix}-lang`, start?.lang ?? currentLanguage());
  const count = text("p", "", `${prefix}-count`);
  const size = () => new TextEncoder().encode(input.value).length;
  const watch = (form: HTMLElement) => {
    const show = () => {
      const bytes = size();
      count.textContent = t("outcome-answer-bytes", {
        bytes: String(bytes),
        max: String(MAX_TEXT_BYTES),
      });
      count.classList.toggle("error-text", bytes > MAX_TEXT_BYTES);
      const send = form.querySelector<HTMLButtonElement>(".outcome-send");
      if (send) send.disabled = bytes > MAX_TEXT_BYTES || input.value.trim() === "";
    };
    input.addEventListener("input", show);
    show();
  };
  return {
    nodes: [field(labels.text, input), field(labels.language, language), count],
    value: () => input.value.trim(),
    lang: () => language.value,
    watch,
  };
}

/// Opens a form in `slot`, in place of any other. Pressing the button of the
/// open form closes it.
export function toggleForm(slot: HTMLElement, kind: string, make: () => HTMLElement): void {
  const open = slot.querySelector(".outcome-form");
  const same = open?.classList.contains(kind);
  open?.remove();
  if (!same) slot.appendChild(make());
}

/// Says that the other party runs the exchange of the deal, or that this node
/// could not check who does.
export function ownerWarning(homeExchange: string, otherDid: string): HTMLElement {
  const box = document.createElement("div");
  box.className = "outcome-owner-warning";
  void homeNoticeLines(homeExchange, { otherDid }).then((lines) => {
    const told = ".home-notice-warning, .home-notice-unchecked";
    box.append(...lines.filter((line) => line.matches(told)));
  });
  return box;
}
