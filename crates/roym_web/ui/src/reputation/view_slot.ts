// The place where a person looks up what is known about another: by a quote, an
// offer, a contact. It starts closed. The code behind it loads apart from the
// screens.

import { errText, text } from "../dom";
import { loadReputationTexts, t } from "../i18n/i18n";
import { whoami } from "../session/login";
import type { Sender } from "./signer_line";

export interface ViewTarget {
  /// The person looked up.
  subject: string;
  /// The place of the button, so that a redraw opens the view only where the
  /// person opened it.
  place: string;
  /// The exchange where the reader themself found that person, when they did.
  /// Never a value that the person looked up chose.
  foundAt?: string;
  /// Set when the button stands under a card that was shown in a chat: what
  /// can be said about who sent it.
  sender?: Sender;
}

/// The places whose view is open, kept while the page is open so that a redraw
/// does not close it.
const opened = new Set<string>();

const keyOf = (target: ViewTarget) => `${target.subject}\n${target.place}`;

let self: Promise<string> | undefined;

function selfDid(): Promise<string> {
  self ??= whoami()
    .then((me) => me?.person_did ?? "")
    .catch(() => "");
  return self;
}

/// A redraw builds its content apart from the page and puts it there before the
/// next task starts. So a screen must not wait for the node after it has built
/// a view, or an open view stays blank.
const nextTask = () => new Promise<void>((done) => setTimeout(done, 0));

function load(host: HTMLElement, target: ViewTarget): void {
  Promise.all([import("./view_panel"), loadReputationTexts(), selfDid(), nextTask()])
    .then(([{ renderView }, , me]) => {
      // A view asks exchanges about the person, so one that nobody can see is
      // not drawn.
      if (!host.isConnected) return;
      if (opened.has(keyOf(target)) && me !== target.subject) renderView(host, target, me);
    })
    .catch((err: unknown) => {
      if (opened.has(keyOf(target))) host.replaceChildren(text("p", errText(err), "error-text"));
    });
}

/// Drops what the exchanges listed about the person, so that opening the view
/// again reads it again.
function forget(subject: string): void {
  import("./published_part")
    .then(({ forgetPublished }) => forgetPublished(subject))
    .catch((err: unknown) => console.error("could not drop what was read", err));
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
    if (opened.delete(keyOf(target))) {
      body.replaceChildren();
      forget(subject);
    } else {
      opened.add(keyOf(target));
      load(body, target);
    }
  };
  box.append(toggle, body);
  void selfDid().then((me) => {
    if (me === subject) box.replaceChildren();
  });
  if (opened.has(keyOf(target))) load(body, target);
  return box;
}
