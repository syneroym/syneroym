// The form by which a person shows the other person of a direct chat one of
// their deals, or numbers about all of them. Nothing goes before Send.

import { DEAL_STATE_WORDS } from "../cards/templates/agreement_progress";
import { standingLines, type StandingCardData } from "../cards/templates/standing_card";
import { type NameOf, readContactNamesWithAddress } from "../contacts/names";
import { errText, text } from "../dom";
import { formatUtcDate } from "../i18n/format";
import { codeWord, lookupText, messageId, t } from "../i18n/i18n";
import { call, refusalCode, RpcError } from "../rpc";
import { button } from "./form_parts";

const REFUSALS = new Map<string, string>([
  ["not-a-direct-chat", messageId("show-refused-not-a-direct-chat")],
  ["deal-not-formed", messageId("show-refused-deal-not-formed")],
  ["answer-too-large", messageId("show-refused-answer-too-large")],
  ["outstanding-unknown", messageId("show-refused-outstanding-unknown")],
  ["too-many-currencies", messageId("show-refused-too-many-currencies")],
  ["nothing-to-show", messageId("show-refused-nothing-to-show")],
]);

export function showErrText(err: unknown): string {
  const code = err instanceof RpcError ? refusalCode(err) : undefined;
  return (code === undefined ? undefined : lookupText(REFUSALS, code)) ?? errText(err);
}

interface ShowableDeal {
  agreement: string;
  other_did: string;
  formed_at_secs: number;
  state?: string;
}

type Item = { kind: "deal"; agreement: string } | { kind: "standing-card" };

interface Hooks {
  onSent: () => Promise<void>;
  close: () => void;
}

interface Form {
  conversation: string;
  hooks: Hooks;
  chosen?: Item;
  sending: boolean;
  deals: HTMLElement;
  /// The deals that stand in the list.
  listed: Set<string>;
  names: Promise<NameOf>;
  /// How far the node's list was read.
  loaded: number;
  more: HTMLButtonElement;
  send: HTMLButtonElement;
  failure: HTMLElement;
}

function choice(form: Form, item: Item, words: string): HTMLElement {
  const label = document.createElement("label");
  label.className = `show-choice show-choice-${item.kind}`;
  const radio = document.createElement("input");
  radio.type = "radio";
  radio.name = `show-${form.conversation}`;
  radio.onchange = () => {
    form.chosen = item;
    form.send.disabled = form.sending;
  };
  label.append(radio, text("span", words));
  return label;
}

function dealWords(deal: ShowableDeal, nameOf: NameOf): string {
  const words = t("show-deal-choice", {
    other: nameOf(deal.other_did),
    date: formatUtcDate(deal.formed_at_secs),
  });
  return deal.state ? `${words} (${codeWord(DEAL_STATE_WORDS, deal.state)})` : words;
}

async function loadDeals(form: Form): Promise<void> {
  form.more.disabled = true;
  form.failure.textContent = "";
  try {
    const out = await call<{ deals: ShowableDeal[]; more: boolean }>(
      "transaction.showable-deals",
      { offset: form.loaded },
    );
    const nameOf = await form.names;
    form.loaded += out.deals.length;
    // A deal that formed since the last page moves the older ones along.
    const fresh = out.deals.filter((deal) => !form.listed.has(deal.agreement));
    for (const deal of fresh) form.listed.add(deal.agreement);
    form.deals.append(
      ...fresh.map((deal) =>
        choice(form, { kind: "deal", agreement: deal.agreement }, dealWords(deal, nameOf)),
      ),
    );
    form.more.hidden = !out.more;
  } catch (err) {
    form.failure.textContent = showErrText(err);
    form.more.hidden = false;
  }
  form.more.disabled = false;
}

/// The numbers are shown before the person sends them.
async function loadStandingCard(form: Form, host: HTMLElement): Promise<void> {
  try {
    const numbers = await call<StandingCardData>("transaction.standing-card", {});
    const lines = standingLines(numbers).map((words) => text("p", words, "show-number"));
    host.replaceChildren(
      choice(form, { kind: "standing-card" }, t("show-standing-choice")),
      ...lines,
    );
  } catch (err) {
    const retry = button(t("messages-retry-button"), "show-standing-retry", () => {
      void loadStandingCard(form, host);
    });
    host.replaceChildren(text("p", showErrText(err), "show-standing-refused"), retry);
  }
}

async function send(form: Form): Promise<void> {
  const item = form.chosen;
  if (!item || form.sending) return;
  form.sending = true;
  form.send.disabled = true;
  form.failure.textContent = "";
  try {
    const params = { conversation: form.conversation, item };
    const out = await call<{ sent: boolean }>("transaction.show", params);
    if (out.sent) {
      form.hooks.close();
      await form.hooks.onSent();
      return;
    }
    form.failure.textContent = t("show-not-sent");
  } catch (err) {
    form.failure.textContent = showErrText(err);
  }
  form.sending = false;
  form.send.disabled = false;
}

function newForm(conversation: string, hooks: Hooks): Form {
  const sendButton = button(t("show-send"), "show-send", () => void send(form));
  sendButton.disabled = true;
  const more = button(t("show-more"), "show-more", () => void loadDeals(form));
  more.hidden = true;
  const form: Form = {
    conversation,
    hooks,
    sending: false,
    deals: document.createElement("div"),
    listed: new Set(),
    names: readContactNamesWithAddress(),
    loaded: 0,
    more,
    send: sendButton,
    failure: text("p", "", "error-text show-error"),
  };
  return form;
}

export function renderShowForm(host: HTMLElement, conversation: string, hooks: Hooks): void {
  const form = newForm(conversation, hooks);
  const root = document.createElement("div");
  root.className = "show-form";
  const numbers = document.createElement("div");
  root.append(
    text("h4", t("show-heading")),
    text("p", t("show-warning"), "show-warning"),
    numbers,
    form.deals,
    form.more,
    form.failure,
    form.send,
    button(t("common-cancel"), "show-cancel", hooks.close),
  );
  host.replaceChildren(root);
  void loadStandingCard(form, numbers);
  void loadDeals(form);
}
