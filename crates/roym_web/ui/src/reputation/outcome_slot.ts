// The place in a deal panel where a person publishes how the deal ended and
// writes an opinion about it. It starts closed: a thread with many deals must not ask an exchange about each of
// them. The code behind it loads apart from the screens.

import { errText, text } from "../dom";
import { loadReputationTexts, t } from "../i18n/i18n";
import { watchedStanding } from "./deal_watches";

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
  Promise.all([import("./outcome_panel"), loadReputationTexts()])
    .then(([{ renderOutcome }]) => {
      // A chat thread can be drawn again while an older drawing still waits for
      // the node. A panel of that drawing never reaches the page, and must not
      // take the part over.
      if (host.isConnected && isOpened(input.agreement)) renderOutcome(host, input);
    })
    .catch((err: unknown) => {
      if (isOpened(input.agreement)) host.replaceChildren(text("p", errText(err), "error-text"));
    });
}

/// The line of a closed deal that the other party wrote about. An open part says
/// more about it, so it hides the line.
function closedNote(agreement: string): HTMLElement[] {
  if (!watchedStanding(agreement)?.other_wrote) return [];
  const note = text("p", t("opinion-closed-note"), "opinion-closed-note");
  note.hidden = opened.has(agreement);
  return [note];
}

export function outcomeSlot(input: OutcomeInput): HTMLElement {
  const box = document.createElement("div");
  box.className = "outcome-part";
  // A deal with no exchange has no record to publish, and only an opinion that
  // the node keeps.
  const home = Boolean(input.homeExchange);
  if (!home) box.appendChild(text("p", t("outcome-no-exchange"), "outcome-none"));
  const body = document.createElement("div");
  body.className = "outcome-body";
  const toggle = document.createElement("button");
  toggle.type = "button";
  toggle.className = home ? "button outcome-open" : "button opinion-open";
  toggle.textContent = home ? t("outcome-open") : t("opinion-open");
  const note = closedNote(input.agreement);
  toggle.onclick = () => {
    const closing = opened.delete(input.agreement);
    if (!closing) opened.add(input.agreement);
    for (const el of note) el.hidden = !closing;
    if (closing) body.replaceChildren();
    else load(body, input);
  };
  box.append(...note, toggle, body);
  if (opened.has(input.agreement)) load(body, input);
  return box;
}
