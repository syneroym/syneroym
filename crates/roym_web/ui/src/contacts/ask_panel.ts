// Asking contacts about one person, and what they showed. The rows of the list
// are made once, so a new read of the answers never takes away a choice.

import { text } from "../dom";
import { onFeed } from "../events";
import { shortAddress } from "../groups/words";
import { formatLocale, t } from "../i18n/i18n";
import type { ReadState } from "../reputation/reader_labels";
import type { PresentationView } from "../reputation/types";
import { sortByName } from "../names";
import { call } from "../rpc";
import { answerCard } from "./answer_card";
import { bringsCard, markOpenWork } from "./open_work";
import { contactErrText } from "./refusals";
import type { AskedQuestion, ContactAnswers, ContactRow } from "./types";

/// What the panel has read of the answers, for a view that says more about them.
export interface ContactsShown {
  state: ReadState;
  /// The answers that arrived and can be shown.
  answers: number;
  /// Whether an answer arrived that cannot be shown.
  unreadable: boolean;
  views: PresentationView[];
}

/// The most contacts that the node lets a person ask about one person.
const MAX_ASKED = 20;

/// What the person ticked and did not ask yet, by the person asked about.
const picks = new Map<string, Set<string>>();

interface Row {
  did: string;
  box: HTMLInputElement;
  status: HTMLElement;
}

interface Panel {
  subject: string;
  names: Map<string, string>;
  rows: Row[];
  picked: Set<string>;
  asked: AskedQuestion[];
  /// The answers of the questions that have one, or why they could not be read.
  answers: Map<string, ContactAnswers | Error>;
  /// Why the node refused the last question to a contact.
  refused: Map<string, string>;
  sending: boolean;
  root: HTMLElement;
  send: HTMLButtonElement;
  limit: HTMLElement;
  results: HTMLElement;
  failure: HTMLElement;
  /// Reads the contacts and the answers again after a failed read.
  retry: HTMLButtonElement;
  list: HTMLElement;
  /// Whether the contacts were read.
  listed: boolean;
  reads: number;
  onRead?: (shown: ContactsShown) => void;
}

const nameOf = (panel: Panel, did: string) => panel.names.get(did) ?? shortAddress(did);

const questionsOf = (panel: Panel, did: string) =>
  panel.asked.filter((q) => q.contact_did === did);

/// The newest question whose answer arrived, at least in part.
const answeredQuestion = (panel: Panel, did: string) =>
  questionsOf(panel, did).find((q) => q.arrived > 0);

/// After a restore the node knows that parts arrived, and cannot show them.
function isLost(panel: Panel, question: AskedQuestion): boolean {
  const read = panel.answers.get(question.question_id);
  return read !== undefined && !(read instanceof Error) && read.answers.length < question.arrived;
}

/// Whether the node would refuse a second question to this contact.
function isOpen(panel: Panel, did: string): boolean {
  const now = Date.now() / 1000;
  return questionsOf(panel, did).some(
    (q) => q.state === "sent" && q.expires_at_secs > now && !isLost(panel, q),
  );
}

function statusWords(panel: Panel, did: string): string {
  const refused = panel.refused.get(did);
  if (refused !== undefined) return refused;
  const [newest] = questionsOf(panel, did);
  if (newest === undefined) return "";
  if (newest.arrived > 0) return t("contact-ask-answered");
  if (newest.state === "not-sent") return t("contact-ask-not-sent");
  if (newest.expires_at_secs <= Date.now() / 1000) return t("contact-ask-no-answer");
  return t("contact-ask-waiting");
}

function drawRows(panel: Panel): void {
  const open = new Set(panel.asked.map((q) => q.contact_did).filter((d) => isOpen(panel, d)));
  const full = open.size + panel.picked.size >= MAX_ASKED;
  for (const row of panel.rows) {
    if (open.has(row.did)) panel.picked.delete(row.did);
    row.box.checked = panel.picked.has(row.did);
    row.box.disabled = panel.sending || open.has(row.did) || (full && !row.box.checked);
    row.status.textContent = statusWords(panel, row.did);
  }
  panel.limit.hidden = !full;
  panel.send.disabled = panel.sending || panel.picked.size === 0;
  markOpenWork(panel.root, panel.sending || panel.picked.size > 0);
}

/// What one contact showed, under their name.
function contactGroup(panel: Panel, question: AskedQuestion): HTMLElement {
  const name = nameOf(panel, question.contact_did);
  const group = document.createElement("div");
  group.className = "contact-answer-group";
  group.appendChild(text("h4", t("contact-answer-from", { name })));
  const read = panel.answers.get(question.question_id);
  if (read === undefined) return group;
  if (read instanceof Error) {
    group.appendChild(text("p", contactErrText(read), "error-text"));
    return group;
  }
  const cardsOf = (kind: "deal" | "opinion") =>
    read.answers
      .filter((answer) => answer.content.kind === kind)
      .map((answer) => {
        const key = `contact:${question.question_id}:${answer.part}`;
        return answerCard({ content: answer.content, contactDid: question.contact_did, name, key });
      });
  group.append(...cardsOf("deal"));
  const opinions = cardsOf("opinion");
  if (opinions.length > 0) {
    const heading = text("h5", t("contact-answer-opinions-heading"), "contact-answer-subheading");
    group.append(heading, ...opinions);
  }
  if (isLost(panel, question)) {
    group.appendChild(text("p", t("contact-answer-lost", { name }), "contact-answer-lost"));
  } else if (question.of !== undefined && question.arrived < question.of) {
    const parts = { arrived: String(question.arrived), of: String(question.of) };
    group.appendChild(text("p", t("contact-answer-parts", parts), "contact-answer-parts"));
  }
  return group;
}

/// Counts contacts, never cards.
function drawResults(panel: Panel): void {
  const asked = [...new Set(panel.asked.map((q) => q.contact_did))].filter((did) =>
    questionsOf(panel, did).some((q) => q.state === "sent" || q.arrived > 0),
  );
  const answered = asked
    .map((did) => answeredQuestion(panel, did))
    .filter((q) => q !== undefined);
  if (asked.length === 0) {
    panel.results.replaceChildren();
    return;
  }
  const counts = { answered: String(answered.length), asked: String(asked.length) };
  panel.results.replaceChildren(
    text("p", t("contact-ask-count", counts), "contact-ask-count"),
    ...answered.map((q) => contactGroup(panel, q)),
  );
}

function report(panel: Panel, state: ReadState): void {
  const reads = [...panel.answers.values()];
  const answers = reads.flatMap((read) => (read instanceof Error ? [] : read.answers));
  const unreadable =
    reads.some((read) => read instanceof Error) || panel.asked.some((q) => isLost(panel, q));
  const views = answers.map((answer) => answer.content.view);
  panel.onRead?.({ state, answers: answers.length, unreadable, views });
}

async function readAnswers(question: AskedQuestion): Promise<[string, ContactAnswers | Error]> {
  const { question_id } = question;
  try {
    return [question_id, await call<ContactAnswers>("transaction.contact-answers", { question_id })];
  } catch (err) {
    return [question_id, err as Error];
  }
}

function failed(panel: Panel, err: unknown): void {
  panel.failure.textContent = contactErrText(err);
  panel.retry.hidden = false;
  report(panel, "failed");
}

/// Reads the questions and their answers again. A read that a newer one has
/// passed draws nothing.
async function refresh(panel: Panel): Promise<void> {
  const mine = ++panel.reads;
  try {
    const params = { subject_did: panel.subject };
    const out = await call<{ questions: AskedQuestion[] }>("transaction.asked-contacts", params);
    const read = [];
    for (const question of out.questions.filter((q) => q.arrived > 0)) {
      read.push(await readAnswers(question));
    }
    if (mine !== panel.reads) return;
    panel.asked = out.questions;
    panel.answers = new Map(read);
    if (panel.listed) {
      panel.failure.textContent = "";
      panel.retry.hidden = true;
    }
    report(panel, "read");
  } catch (err) {
    if (mine !== panel.reads) return;
    failed(panel, err);
  }
  drawRows(panel);
  drawResults(panel);
}

/// Asks one contact after another. A refusal stands beside its name and stops
/// no other question.
async function ask(panel: Panel): Promise<void> {
  const chosen = panel.rows.map((row) => row.did).filter((did) => panel.picked.has(did));
  panel.sending = true;
  drawRows(panel);
  for (const contact_did of chosen) {
    panel.refused.delete(contact_did);
    try {
      await call("transaction.ask-contact", { subject_did: panel.subject, contact_did });
    } catch (err) {
      panel.refused.set(contact_did, contactErrText(err));
    }
    panel.picked.delete(contact_did);
  }
  await refresh(panel);
  panel.sending = false;
  drawRows(panel);
}

function contactRow(panel: Panel, contact: ContactRow): HTMLElement {
  const did = contact.person_did;
  const item = document.createElement("div");
  item.className = "ask-contact";
  const label = document.createElement("label");
  const box = document.createElement("input");
  box.type = "checkbox";
  box.onchange = () => {
    if (box.checked) panel.picked.add(did);
    else panel.picked.delete(did);
    drawRows(panel);
  };
  const star = contact.favourite ? " ★" : "";
  label.append(box, text("span", `${nameOf(panel, did)}${star}`, "ask-contact-name"));
  const status = text("span", "", "ask-contact-status");
  item.append(label, status);
  panel.rows.push({ did, box, status });
  return item;
}

/// The contacts that can get a question, favourites first and then by name.
async function readContacts(panel: Panel): Promise<void> {
  const { list } = panel;
  const all = await call<ContactRow[]>("contacts.list", {});
  for (const c of all) {
    if (c.display_name) panel.names.set(c.person_did, c.display_name);
  }
  const askable = all.filter((c) => c.person_did !== panel.subject && c.conversation_address);
  const sorted = sortByName(askable, (c) => c.display_name ?? "", formatLocale()).sort(
    (a, b) => Number(b.favourite) - Number(a.favourite),
  );
  panel.rows = [];
  list.replaceChildren(...sorted.map((c) => contactRow(panel, c)));
  if (sorted.length === 0) list.appendChild(text("p", t("contact-ask-no-contacts")));
  panel.listed = true;
}

/// The first read of the panel, and the read that the person asks for after a
/// failed one.
async function load(panel: Panel): Promise<void> {
  panel.retry.hidden = true;
  panel.failure.textContent = "";
  if (!panel.listed) panel.list.replaceChildren(text("p", t("contact-ask-reading")));
  try {
    await readContacts(panel);
  } catch (err) {
    panel.list.replaceChildren();
    failed(panel, err);
    return;
  }
  await refresh(panel);
}

function newPanel(subject: string): Panel {
  const root = document.createElement("div");
  root.className = "ask-panel";
  const send = document.createElement("button");
  send.type = "button";
  send.className = "button ask-send";
  send.textContent = t("contact-ask-send");
  send.disabled = true;
  const limit = text("p", t("contact-ask-limit"), "ask-limit");
  limit.hidden = true;
  let picked = picks.get(subject);
  if (!picked) picks.set(subject, (picked = new Set()));
  const retry = document.createElement("button");
  retry.type = "button";
  retry.className = "button ask-retry";
  retry.textContent = t("messages-retry-button");
  retry.hidden = true;
  return {
    subject,
    names: new Map(),
    rows: [],
    picked,
    asked: [],
    answers: new Map(),
    refused: new Map(),
    sending: false,
    root,
    send,
    limit,
    results: document.createElement("div"),
    failure: text("p", "", "error-text"),
    retry,
    list: document.createElement("div"),
    listed: false,
    reads: 0,
  };
}

/// Reads the answers again when a card arrives, until the panel leaves the page.
function follow(panel: Panel): void {
  const stop = onFeed((event) => {
    if (!panel.root.isConnected) stop();
    else if (bringsCard(event)) void refresh(panel);
  });
}

export function renderAskPanel(
  host: HTMLElement,
  subject: string,
  onRead?: (shown: ContactsShown) => void,
): void {
  const panel = newPanel(subject);
  panel.onRead = onRead;
  panel.send.onclick = () => void ask(panel);
  panel.retry.onclick = () => void load(panel);
  panel.root.append(
    text("p", t("contact-ask-warning"), "ask-warning"),
    panel.list,
    panel.limit,
    panel.send,
    panel.failure,
    panel.retry,
    panel.results,
  );
  host.replaceChildren(panel.root);
  follow(panel);
  void load(panel);
}
