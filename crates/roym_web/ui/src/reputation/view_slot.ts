// The place where a person looks up what is known about another: by a quote, an
// offer, a contact. It starts closed. The code behind it loads apart from the
// screens.

import { errText, text } from "../dom";
import { loadReputationTexts, t } from "../i18n/i18n";
import { whoami } from "../session/login";

export interface ViewTarget {
  /// The person looked up.
  subject: string;
  /// The exchange where the reader themself found that person, when they did.
  /// Never a value that the person looked up chose.
  foundAt?: string;
}

/// The people whose view is open, kept while the page is open so that a redraw
/// does not close it.
const opened = new Set<string>();

let self: Promise<string> | undefined;

function selfDid(): Promise<string> {
  self ??= whoami()
    .then((me) => me?.person_did ?? "")
    .catch(() => "");
  return self;
}

function load(host: HTMLElement, target: ViewTarget): void {
  Promise.all([import("./view_panel"), loadReputationTexts(), selfDid()])
    .then(([{ renderView }, , me]) => {
      if (opened.has(target.subject) && me !== target.subject) renderView(host, target, me);
    })
    .catch((err: unknown) => {
      if (opened.has(target.subject)) host.replaceChildren(text("p", errText(err), "error-text"));
    });
}

/// Nothing for the reader themself.
export function viewSlot(target: ViewTarget): HTMLElement {
  const { subject } = target;
  const box = document.createElement("div");
  box.className = "view-part";
  if (!subject) return box;
  const body = document.createElement("div");
  const toggle = document.createElement("button");
  toggle.type = "button";
  toggle.className = "button view-open";
  toggle.textContent = t("view-open");
  toggle.onclick = () => {
    if (opened.delete(subject)) {
      body.replaceChildren();
    } else {
      opened.add(subject);
      load(body, target);
    }
  };
  box.append(toggle, body);
  void selfDid().then((me) => {
    if (me === subject) box.replaceChildren();
  });
  if (opened.has(subject)) load(body, target);
  return box;
}
