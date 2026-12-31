// The form that chooses what to send to a contact. It sends one card a call,
// the opinions first, so that the number of cards is fixed only by a card that
// could be made.

import { DEAL_STATE_WORDS } from "../cards/templates/agreement_progress";
import { text } from "../dom";
import { exchangeName } from "../exchanges/exchange_names";
import { formatUtcDate } from "../i18n/format";
import { codeWord, t } from "../i18n/i18n";
import { call, RpcError } from "../rpc";
import type { ReadOpinionStateOutput } from "../reputation/types";
import { type NameOf, readContactNames } from "./names";
import { markOpenWork } from "./open_work";
import { contactErrText } from "./refusals";
import { standingWords } from "./standing";
import type {
  AnswerContactOutput,
  AnswerKind,
  ContactQuestion,
  NotedItem,
  OfferedDeal,
  QuestionKey,
} from "./types";

/// The most cards that one answer can have.
const MAX_PARTS = 8;

/// What the person did with a form, kept while the page is open so that a redraw
/// does not take it away.
interface Choice {
  open: boolean;
  ticked: Set<string>;
}

const choices = new Map<string, Choice>();

export const questionKey = (key: QuestionKey) => `${key.asker_did}|${key.question_id}`;

function choiceOf(key: QuestionKey): Choice {
  const id = questionKey(key);
  let choice = choices.get(id);
  if (!choice) choices.set(id, (choice = { open: false, ticked: new Set() }));
  return choice;
}

export const isFormOpen = (key: QuestionKey) => choiceOf(key).open;

export function toggleForm(key: QuestionKey): void {
  const choice = choiceOf(key);
  choice.open = !choice.open;
}

interface Item {
  kind: AnswerKind;
  agreement: string;
}

const itemKey = (item: Item) => `${item.kind}:${item.agreement}`;

interface Form {
  key: QuestionKey;
  root: HTMLElement;
  view: ContactQuestion;
  nameOf: NameOf;
  ticked: Set<string>;
  /// The items whose opinion state is being read.
  checking: Set<string>;
  /// Why an item cannot go, or did not go.
  failed: Map<string, string>;
  /// Why the last work on the whole question failed.
  error?: string;
  sending: boolean;
  onChange?: () => void;
}

const notedOf = (form: Form, item: Item): NotedItem | undefined =>
  form.view.items.find((n) => n.kind === item.kind && n.agreement === item.agreement);

/// Whether the question still takes cards.
function takesCards(view: ContactQuestion): boolean {
  const open = view.state === "waiting" || view.state === "begun";
  return open && view.expires_at_secs > Date.now() / 1000;
}

/// How many more items can be ticked.
function room(form: Form): number {
  const most = form.view.of ?? MAX_PARTS;
  return most - form.view.items.length - form.ticked.size - form.checking.size;
}

/// Why others cannot read the opinion, when they cannot. It asks the exchange,
/// so only for an opinion that the person ticked.
async function unreadable(agreement: string, home: string): Promise<string | undefined> {
  let read: ReadOpinionStateOutput;
  try {
    const params = { agreement, home_exchange: home };
    read = await call<ReadOpinionStateOutput>("exchange.read-opinion-state", params);
  } catch {
    return "home-exchange-silent";
  }
  const mine = read.mine;
  if (mine?.withdrawal) return "opinion-withdrawn";
  const shown = mine?.state === "checked" && mine.removed_at_secs === undefined;
  return read.state === "published" && shown ? undefined : "opinion-not-published";
}

async function tick(form: Form, deal: OfferedDeal, item: Item, on: boolean): Promise<void> {
  const id = itemKey(item);
  form.failed.delete(id);
  if (!on) {
    form.ticked.delete(id);
  } else if (item.kind === "opinion" && deal.opinion?.at === "at-exchange") {
    form.checking.add(id);
    draw(form);
    const code = await unreadable(deal.agreement, deal.opinion.home_exchange);
    form.checking.delete(id);
    if (code === undefined) form.ticked.add(id);
    else form.failed.set(id, refusalWords(code));
  } else {
    form.ticked.add(id);
  }
  draw(form);
}

const refusalWords = (code: string) =>
  contactErrText(new RpcError(-32602, code, "Other", { code }));

/// Sends one card. False when the node did not keep it, so that the number of
/// cards is as free as before.
async function sendItem(form: Form, item: Item, of: number): Promise<boolean> {
  const id = itemKey(item);
  form.failed.delete(id);
  try {
    const params = { ...form.key, item: { kind: item.kind, agreement: item.agreement }, of };
    const out = await call<AnswerContactOutput>("transaction.answer-contact", params);
    if (!out.sent) {
      // The node keeps a card that may still arrive, and forgets one that the
      // chat refused.
      await reread(form);
      if (!notedOf(form, item)) {
        form.failed.set(id, t("contact-question-did-not-go"));
        return false;
      }
    }
    form.ticked.delete(id);
    return true;
  } catch (err) {
    form.failed.set(id, contactErrText(err));
    return false;
  }
}

/// The ticked items, the opinions first.
function chosen(form: Form): Item[] {
  const items = (["opinion", "deal"] as AnswerKind[]).flatMap((kind) =>
    form.view.deals.map((deal) => ({ kind, agreement: deal.agreement })),
  );
  return items.filter((item) => form.ticked.has(itemKey(item)));
}

/// Reads the question again, so the form shows what the node holds.
async function reread(form: Form): Promise<void> {
  try {
    form.view = await call<ContactQuestion>("transaction.contact-question", { ...form.key });
  } catch (err) {
    form.error = contactErrText(err);
  }
}

async function working(form: Form, work: () => Promise<void>): Promise<void> {
  form.error = undefined;
  form.sending = true;
  draw(form);
  await work();
  await reread(form);
  form.sending = false;
  draw(form);
  form.onChange?.();
}

/// Until a card is noted, the number of cards is free. So a first card that
/// cannot be made stops the others, and the person can choose again.
async function send(form: Form): Promise<void> {
  const items = chosen(form);
  const of = form.view.of ?? items.length;
  let noted = form.view.of !== undefined;
  for (const item of items) {
    if (await sendItem(form, item, of)) noted = true;
    else if (!noted) return;
  }
}

async function decline(form: Form): Promise<void> {
  try {
    await call("transaction.decline-contact", { ...form.key });
    form.ticked.clear();
  } catch (err) {
    form.error = contactErrText(err);
  }
}

function button(label: string, className: string, onClick: () => void): HTMLButtonElement {
  const el = document.createElement("button");
  el.type = "button";
  el.className = `button ${className}`;
  el.textContent = label;
  el.onclick = onClick;
  return el;
}

/// An item that the node noted: it went, or it can be sent again.
function notedEls(form: Form, item: Item, noted: NotedItem): HTMLElement[] {
  const opinion = item.kind === "opinion";
  if (noted.sent) {
    const words = opinion ? t("contact-question-sent-opinion") : t("contact-question-sent-deal");
    return [text("p", words, "contact-item-sent")];
  }
  const words = opinion ? t("contact-question-unsent-opinion") : t("contact-question-unsent-deal");
  const out = [text("p", words, "contact-item-unsent")];
  if (takesCards(form.view)) {
    const again = () =>
      void working(form, async () => {
        await sendItem(form, item, form.view.of ?? 1);
      });
    const retry = button(t("contact-question-send-again"), "contact-send-again", again);
    retry.disabled = form.sending;
    out.push(retry);
  }
  return out;
}

function itemEls(form: Form, deal: OfferedDeal, kind: AnswerKind): HTMLElement[] {
  const item = { kind, agreement: deal.agreement };
  const id = itemKey(item);
  const failed = form.failed.get(id);
  const why = failed === undefined ? [] : [text("p", failed, "error-text")];
  const noted = notedOf(form, item);
  if (noted) return [...notedEls(form, item, noted), ...why];
  if (!takesCards(form.view)) return why;

  const label = document.createElement("label");
  label.className = `contact-item-${kind}`;
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = form.ticked.has(id) || form.checking.has(id);
  box.disabled = form.sending || form.checking.has(id) || (!box.checked && room(form) <= 0);
  box.onchange = () => void tick(form, deal, item, box.checked);
  const words =
    kind === "opinion" ? t("contact-question-send-opinion") : t("contact-question-send-deal");
  label.append(box, text("span", words));
  return [label, ...why];
}

function dealEl(form: Form, deal: OfferedDeal): HTMLElement {
  const box = document.createElement("div");
  box.className = "contact-deal";
  const date = formatUtcDate(deal.formed_at_secs);
  box.appendChild(text("h5", t("contact-question-deal", { date })));
  if (deal.state) {
    const state = codeWord(DEAL_STATE_WORDS, deal.state);
    box.appendChild(text("p", t("progress-status", { state }), "contact-deal-state"));
  }
  box.append(...itemEls(form, deal, "deal"));
  if (deal.opinion) {
    if (deal.opinion.at === "at-exchange") {
      const name = exchangeName(deal.opinion.home_exchange);
      box.appendChild(text("p", t("contact-question-at-exchange", { name })));
    }
    box.append(...itemEls(form, deal, "opinion"));
  }
  return box;
}

/// What the person who asked will get, said before anything is sent.
function aboutEls(form: Form): HTMLElement[] {
  const asker = form.nameOf(form.view.asker_did);
  const lines = [
    t("contact-question-deal-shows"),
    t("contact-question-opinion-shows"),
    t("contact-question-keeps", { asker }),
    ...(form.view.of === undefined ? [t("contact-question-choose-all")] : []),
  ];
  return lines.map((line) => text("p", line, "contact-form-about"));
}

function actionEls(form: Form): HTMLElement[] {
  const sendButton = button(t("contact-question-send"), "contact-send", () =>
    void working(form, () => send(form)),
  );
  sendButton.disabled = form.sending || form.checking.size > 0 || form.ticked.size === 0;
  const begun = form.view.state === "begun";
  const words = begun ? t("contact-question-nothing-more") : t("contact-question-nothing");
  const nothing = button(words, "contact-nothing", () => void working(form, () => decline(form)));
  nothing.disabled = form.sending;
  return [sendButton, nothing];
}

function draw(form: Form): void {
  const { view } = form;
  const subject = view.subject_did ? form.nameOf(view.subject_did) : "";
  const asker = form.nameOf(view.asker_did);
  const head = subject
    ? [text("p", t("contact-question-about", { asker, subject }), "contact-form-head")]
    : [];
  if (view.of !== undefined) {
    const sent = String(view.items.filter((n) => n.sent).length);
    head.push(text("p", t("contact-question-progress", { sent, of: String(view.of) })));
  }
  const open = takesCards(view);
  if (!open) {
    const waiting = view.state === "waiting" || view.state === "begun";
    head.push(text("p", standingWords(waiting ? "expired" : view.state), "contact-standing"));
  }
  const deals = view.deals.map((deal) => dealEl(form, deal));
  const none = open && deals.length === 0 ? [text("p", t("contact-question-no-deals"))] : [];
  form.root.replaceChildren(
    ...head,
    ...(open ? aboutEls(form) : []),
    ...deals,
    ...none,
    ...(form.error === undefined ? [] : [text("p", form.error, "error-text")]),
    ...(open ? actionEls(form) : []),
  );
  const busy = form.sending || form.ticked.size > 0 || form.checking.size > 0;
  markOpenWork(form.root, open && busy);
}

export function renderQuestionForm(
  host: HTMLElement,
  key: QuestionKey,
  onChange?: () => void,
): void {
  const root = document.createElement("div");
  root.className = "contact-form";
  host.replaceChildren(root);
  const read = call<ContactQuestion>("transaction.contact-question", { ...key });
  Promise.all([read, readContactNames()])
    .then(([view, nameOf]) => {
      const { ticked } = choiceOf(key);
      const form = {
        key,
        root,
        view,
        nameOf,
        ticked,
        checking: new Set<string>(),
        failed: new Map<string, string>(),
        sending: false,
        onChange,
      };
      draw(form);
    })
    .catch((err: unknown) => root.replaceChildren(text("p", contactErrText(err), "error-text")));
}
