// The place in a deal panel where a person publishes how the deal ended. It
// starts closed: a thread with many deals must not ask an exchange about each of
// them. The code behind it loads apart from the screens.

import { errText, text } from "../dom";
import { t } from "../i18n/i18n";

export interface OutcomeCommitment {
  id: string;
  kind?: string;
  resource_kind?: string;
  /// The local description of the commitment, when the deal has one.
  description: string;
}

export interface OutcomeInput {
  agreement: string;
  myDid: string;
  /// The exchange the deal names, when it names one.
  homeExchange?: string;
  commitments: OutcomeCommitment[];
}

/// The deals whose part is open, kept while the page is open so that a redraw of
/// the thread does not close them.
const opened = new Set<string>();

/// A read that ends after the person closed the part must not draw it again.
export function isOpened(agreement: string): boolean {
  return opened.has(agreement);
}

function load(host: HTMLElement, input: OutcomeInput): void {
  import("./outcome_panel")
    .then(({ renderOutcome }) => {
      if (isOpened(input.agreement)) renderOutcome(host, input);
    })
    .catch((err: unknown) => {
      if (isOpened(input.agreement)) host.replaceChildren(text("p", errText(err), "error-text"));
    });
}

export function outcomeSlot(input: OutcomeInput): HTMLElement {
  const box = document.createElement("div");
  box.className = "outcome-part";
  if (!input.homeExchange) {
    box.appendChild(text("p", t("outcome-no-exchange"), "outcome-none"));
    return box;
  }
  const body = document.createElement("div");
  body.className = "outcome-body";
  const toggle = text("button", t("outcome-open"), "button outcome-open") as HTMLButtonElement;
  toggle.type = "button";
  toggle.onclick = () => {
    if (opened.delete(input.agreement)) {
      body.replaceChildren();
      return;
    }
    opened.add(input.agreement);
    load(body, input);
  };
  box.append(toggle, body);
  if (opened.has(input.agreement)) load(body, input);
  return box;
}
