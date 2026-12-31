// The view of one person: what they show, what the reader's contacts showed,
// and what exchanges list about them, with the warnings that follow from all of
// it.

import { type ContactsShown, renderAskPanel } from "../contacts/ask_panel";
import { readContactNames } from "../contacts/names";
import { text } from "../dom";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import { renderPublishedPart } from "./published_part";
import { manyInOneDay, type ReadOfExchange, trustWarning } from "./reader_labels";
import { renderShownPart, type ShownRead } from "./shown_part";
import type { PresentationView } from "./types";
import type { ViewTarget } from "./view_slot";

/// What the parts of one view have read.
interface Reads {
  subject: string;
  self: string;
  shown: ShownRead;
  contacts: ContactsShown;
  exchanges: ReadOfExchange[];
  warnings: HTMLElement;
}

/// The deals of every source, which may hold one deal twice.
function dealsOf(reads: Reads): PresentationView[] {
  const checked = <T extends { state: string }>(items: T[]) =>
    items.filter((item) => item.state === "checked");
  return [
    ...reads.shown.views,
    ...reads.contacts.views,
    ...reads.exchanges.flatMap((e) =>
      checked(e.records).flatMap((item) => item.record?.view ?? []),
    ),
    ...reads.exchanges.flatMap((e) =>
      checked(e.opinions).flatMap((item) => item.opinion?.view ?? []),
    ),
  ];
}

const warning = (kind: string, words: string) =>
  text("p", words, `view-warning view-warning-${kind}`);

function drawWarnings(reads: Reads): void {
  const out: HTMLElement[] = [];
  const trust = trustWarning(reads.self, reads.contacts, reads.exchanges);
  if (reads.shown.state !== "reading") {
    if (trust === "nobody") out.push(warning("nobody", t("view-warn-nobody")));
    if (trust === "incomplete") out.push(warning("incomplete", t("view-warn-incomplete")));
  }
  if (manyInOneDay(reads.subject, dealsOf(reads))) {
    out.push(warning("many", t("view-warn-many-in-day")));
  }
  reads.warnings.replaceChildren(...out);
}

/// Who the view is about. Under a card that was shown in a chat it also says
/// that the signer may not be the sender.
function headerOf(target: ViewTarget): HTMLElement[] {
  const { subject, fromCard } = target;
  const words = (name: string) => t("view-about", { name });
  const about = text("p", words(shortAddress(subject)), "view-subject");
  void readContactNames().then((nameOf) => {
    about.textContent = words(nameOf(subject));
  });
  if (!fromCard) return [about];
  return [about, text("p", t("shown-sender-unchecked"), "shown-sender-unchecked")];
}

function column(kind: string, title: string): { box: HTMLElement; body: HTMLElement } {
  const box = document.createElement("div");
  box.className = `view-column view-column-${kind}`;
  const body = document.createElement("div");
  box.append(text("h4", title, "view-column-heading"), body);
  return { box, body };
}

export function renderView(host: HTMLElement, target: ViewTarget, self: string): void {
  const { subject, foundAt } = target;
  const reads: Reads = {
    subject,
    self,
    shown: { state: "reading", views: [] },
    contacts: { state: "reading", answers: 0, unreadable: false, views: [] },
    exchanges: [{ state: "reading", records: [], opinions: [] }],
    warnings: document.createElement("div"),
  };
  const panel = document.createElement("div");
  panel.className = "view-panel";
  const columns = document.createElement("div");
  columns.className = "view-columns";
  const shown = column("shown", t("view-shown-heading"));
  const contacts = column("contacts", t("view-contacts-heading"));
  const published = column("published", t("view-published-heading"));
  const opinions = document.createElement("div");
  opinions.className = "view-opinions";
  columns.append(shown.box, contacts.box, published.box);
  panel.append(...headerOf(target), reads.warnings, columns, opinions);
  host.replaceChildren(panel);

  renderShownPart(shown.body, subject, (read) => {
    reads.shown = read;
    drawWarnings(reads);
  });
  renderAskPanel(contacts.body, subject, (read) => {
    reads.contacts = read;
    drawWarnings(reads);
  });
  const hosts = { records: published.body, opinions };
  renderPublishedPart(hosts, subject, foundAt, (read) => {
    reads.exchanges = read;
    drawWarnings(reads);
  });
}
