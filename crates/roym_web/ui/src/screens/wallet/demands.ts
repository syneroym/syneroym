// The wallet's demand lists: the requests this node sent, and the ones it
// must answer. A holder reads the proof it holds; an issuer answers with a
// quote or a decline.

import { errText, field, labelled, text } from "../../dom";
import { formatDateTime, timeElement } from "../../i18n/format";
import { codeWord, messageId, t } from "../../i18n/i18n";
import { formatMinor } from "../../money";
import { openTab } from "../../navigation";
import { openQuoteForm } from "../../quote_form/form";
import { call } from "../../rpc";

interface DemandAnswer {
  kind: string;
  record_id: string;
  at_secs: number;
  code?: string;
  reason?: { lang: string; text: string };
}

interface PriceCheck {
  kind: string;
  listed_minor?: number;
  declared_minor?: number;
}

export interface HolderDemandItem {
  record_id: string;
  eep_id: string;
  version: number;
  issuer_did: string;
  currency: string;
  face_value_minor: number;
  offering_title: string;
  state: string;
  answer_by_secs: number;
  evidence: {
    delivered_receipt: boolean;
    call_failed: boolean;
    stored_proof: boolean;
    direct_delivered: boolean;
    never_through: boolean;
  };
  level?: string;
  issuer_mailbox?: string;
  answer?: DemandAnswer;
  price_check?: PriceCheck;
}

export interface IssuerDemandItem {
  record_id: string;
  eep_id: string;
  version: number;
  holder_did: string;
  intent_id: string;
  offering_title: string;
  variant_id?: string;
  conversation_address: string;
  currency: string;
  face_value_minor: number;
  state: string;
  answer_by_secs: number;
  received_at_secs: number;
  note?: { lang: string; text: string };
  decline_send_state?: string;
  quote_record_id?: string;
}

interface DemandList {
  sent?: HolderDemandItem[];
  received?: IssuerDemandItem[];
}

interface DemandDetail {
  record_id: string;
  eep_id: string;
  version: number;
  holder_did: string;
  intent_id: string;
  offering_title: string;
  variant_id?: string;
  conversation_address: string;
  currency: string;
  face_value_minor: number;
  demand_envelope: string;
  version_envelope: string;
  proofs: string[];
}

const STATE_WORDS = new Map<string, string>([
  ["sent", messageId("demand-state-sent")],
  ["deposited", messageId("demand-state-deposited")],
  ["delivered", messageId("demand-state-delivered")],
  ["call-failed", messageId("demand-state-call-failed")],
  ["undeliverable", messageId("demand-state-undeliverable")],
  ["received", messageId("demand-state-received")],
  ["quoted", messageId("demand-state-quoted")],
  ["declined", messageId("demand-state-declined")],
  ["unanswered", messageId("demand-state-unanswered")],
  ["answered-late", messageId("demand-state-answered-late")],
]);

const LEVEL_WORDS = new Map<string, string>([
  ["received-not-answered", messageId("demand-level-received-not-answered")],
  ["stored-service-error", messageId("demand-level-stored-service-error")],
  ["stored-never-collected", messageId("demand-level-stored-never-collected")],
  ["received-no-proof", messageId("demand-level-received-no-proof")],
  ["could-not-reach", messageId("demand-level-could-not-reach")],
  ["no-proof", messageId("demand-level-no-proof")],
]);

const CODE_WORDS = new Map<string, string>([
  ["version-unknown", messageId("demand-code-version-unknown")],
  ["version-superseded", messageId("demand-code-version-superseded")],
  ["eep-closed", messageId("demand-code-eep-closed")],
  ["eep-expired", messageId("demand-code-eep-expired")],
  ["eep-claimed", messageId("demand-code-eep-claimed")],
  ["demand-late", messageId("demand-code-demand-late")],
  ["offering-withdrawn", messageId("demand-code-offering-withdrawn")],
  ["split-limit", messageId("demand-code-split-limit")],
  ["not-holder", messageId("demand-code-not-holder")],
]);

function stateWord(code: string): string {
  return codeWord(STATE_WORDS, code);
}

function answerBy(value: number): HTMLElement {
  const p = document.createElement("p");
  p.className = "wallet-demand-answer-by";
  labelled(p, t("demand-answer-by"), timeElement(value));
  return p;
}

function declineLine(answer: DemandAnswer): HTMLElement {
  const reason =
    answer.reason?.text ??
    (answer.code ? codeWord(CODE_WORDS, answer.code) : t("demand-state-declined"));
  return text("p", reason, "wallet-demand-decline");
}

function checkProof(item: HolderDemandItem, anchor: HTMLElement): void {
  const out = text("p", "", "wallet-demand-proof");
  const button = text("button", t("demand-check-proof"), "button wallet-demand-check-proof") as HTMLButtonElement;
  button.onclick = async () => {
    button.disabled = true;
    try {
      const detail = await call<DemandDetail>("demand.get", { record_id: item.record_id });
      const proof = detail.proofs[0];
      if (!proof) {
        out.textContent = t("demand-proof-failed", { detail: t("demand-proof-missing") });
        return;
      }
      const checked = await call<{ stored_at_secs: number; mailbox: string }>("evidence.verify", {
        row: "demand",
        record: detail.demand_envelope,
        proof,
        binding: detail.version_envelope,
      });
      out.textContent = t("demand-proof-stored", { time: formatDateTime(checked.stored_at_secs) });
    } catch (err) {
      out.textContent = t("demand-proof-failed", { detail: errText(err) });
    } finally {
      button.disabled = false;
    }
  };
  anchor.append(button, out);
}

function openQuoteFromAnswer(item: HolderDemandItem, answer: DemandAnswer, anchor: HTMLElement): void {
  const open = text("button", t("demand-open-quote"), "button wallet-demand-open-quote") as HTMLButtonElement;
  open.onclick = async () => {
    open.disabled = true;
    try {
      const detail = await call<DemandDetail>("demand.get", { record_id: item.record_id });
      const opened = await call<{ conversation_id: string }>("conversation.open", {
        address: detail.conversation_address,
      });
      await openTab("messages", { conversationId: opened.conversation_id });
    } catch (err) {
      anchor.appendChild(text("p", errText(err), "wallet-error"));
      open.disabled = false;
    }
  };
  anchor.appendChild(open);
}

function renderSentItem(item: HolderDemandItem): HTMLElement {
  const el = document.createElement("div");
  el.className = `wallet-demand wallet-demand-${item.record_id}`;
  el.appendChild(text("h4", item.offering_title, "wallet-demand-title"));
  el.appendChild(
    text(
      "p",
      t("eep-face-value", { amount: formatMinor(item.face_value_minor, item.currency) }),
      "wallet-demand-value",
    ),
  );
  el.appendChild(text("p", stateWord(item.state), "wallet-demand-state"));
  el.appendChild(answerBy(item.answer_by_secs));
  if (item.level) {
    const level = document.createElement("div");
    level.className = "wallet-demand-level";
    level.appendChild(text("p", codeWord(LEVEL_WORDS, item.level)));
    level.appendChild(text("p", t("demand-level-weaker"), "wallet-demand-weaker"));
    el.appendChild(level);
  }
  if (item.issuer_mailbox === "none") {
    el.appendChild(text("p", t("demand-no-mailbox"), "wallet-demand-no-mailbox"));
  }
  if (item.answer?.kind === "decline") {
    el.appendChild(declineLine(item.answer));
  }
  if (item.state === "answered-late") {
    el.appendChild(text("p", t("demand-state-answered-late"), "wallet-demand-late"));
  }
  if (item.answer?.kind === "quote") {
    openQuoteFromAnswer(item, item.answer, el);
  }
  if (item.evidence.stored_proof) {
    checkProof(item, el);
  }
  return el;
}

function listedAmount(detail: DemandDetail): Promise<number> {
  return call<{ envelope?: string }>("intent.get", { intent_id: detail.intent_id })
    .then((got) => {
      if (!got?.envelope) return detail.face_value_minor;
      return call<{
        verified: boolean;
        payload?: {
          price?: { amount_minor?: number };
          variants?: Array<{ variant_id: string; amount_minor: number }>;
        };
      }>("intent.verify", { envelope: got.envelope }).then((verdict) => {
        if (!verdict.verified || !verdict.payload) return detail.face_value_minor;
        const variant = detail.variant_id
          ? verdict.payload.variants?.find((v) => v.variant_id === detail.variant_id)
          : undefined;
        return variant?.amount_minor ?? verdict.payload.price?.amount_minor ?? detail.face_value_minor;
      });
    })
    .catch(() => detail.face_value_minor);
}

async function prefillFor(detail: DemandDetail): Promise<Record<string, unknown>> {
  const amount = await listedAmount(detail);
  const verified = await call<{ verified?: boolean; record_id?: string }>("eep.verify", {
    envelope: detail.version_envelope,
  }).catch(() => ({ verified: false, record_id: undefined }));
  const eep_record = verified.verified ? (verified.record_id ?? "") : "";
  return {
    currency: detail.currency,
    intent_id: detail.intent_id,
    scope: { lang: "en", text: detail.offering_title },
    commitments: [
      {
        giver: "quote-author",
        resource_kind: "goods-or-service",
        kind: "fulfilment",
        after: [],
        description: { lang: "en", text: detail.offering_title },
        declared_value_minor: amount,
      },
      {
        giver: "counterparty",
        resource_kind: "eep",
        kind: "eep-return",
        after: [],
        description: { lang: "en", text: t("deal-kind-eep-back") },
        declared_value_minor: detail.face_value_minor,
        eep: {
          eep_id: detail.eep_id,
          version: detail.version,
          eep_record,
          face_value_minor: detail.face_value_minor,
        },
      },
    ],
  };
}

function answerWithQuote(item: IssuerDemandItem, anchor: HTMLElement, refresh: () => Promise<void>): void {
  const button = text("button", t("demand-answer-with-quote"), "button wallet-demand-answer") as HTMLButtonElement;
  button.onclick = async () => {
    button.disabled = true;
    try {
      const detail = await call<DemandDetail>("demand.get", { record_id: item.record_id });
      const opened = await call<{ conversation_id: string }>("conversation.open", {
        address: detail.conversation_address,
      });
      const terms = await prefillFor(detail);
      await openQuoteForm(
        anchor,
        {
          record_id: item.record_id,
          card_type: "demand",
          direction: "incoming",
          issuer: detail.holder_did,
          data: { demand_intent_id: detail.intent_id },
        },
        opened.conversation_id,
        refresh,
        { terms },
        undefined,
        detail.holder_did,
      );
    } catch (err) {
      anchor.appendChild(text("p", errText(err), "wallet-error"));
      button.disabled = false;
    }
  };
  anchor.appendChild(button);
}

function declineDemand(item: IssuerDemandItem, anchor: HTMLElement, refresh: () => Promise<void>): void {
  const panel = document.createElement("div");
  panel.className = "wallet-demand-decline-panel";
  panel.style.display = "none";
  const reason = document.createElement("textarea");
  reason.className = "wallet-demand-decline-reason";
  panel.appendChild(field(t("demand-decline-reason"), reason));
  const send = text("button", t("demand-decline-confirm"), "button wallet-demand-decline-confirm") as HTMLButtonElement;
  const error = text("p", "", "wallet-error");
  send.onclick = async () => {
    send.disabled = true;
    try {
      await call("demand.decline", {
        record_id: item.record_id,
        reason: reason.value.trim() === "" ? null : { lang: "en", text: reason.value.trim() },
      });
      await refresh();
    } catch (err) {
      error.textContent = t("demand-decline-failed", { detail: errText(err) });
      send.disabled = false;
    }
  };
  panel.append(send, error);

  const open = text("button", t("demand-decline"), "button wallet-demand-decline") as HTMLButtonElement;
  open.onclick = () => {
    open.disabled = true;
    panel.style.display = "block";
  };
  anchor.append(open, panel);
}

function renderReceivedItem(
  item: IssuerDemandItem,
  refresh: () => Promise<void>,
): HTMLElement {
  const el = document.createElement("div");
  el.className = `wallet-demand wallet-demand-${item.record_id}`;
  el.appendChild(text("h4", item.offering_title, "wallet-demand-title"));
  el.appendChild(
    text(
      "p",
      t("eep-face-value", { amount: formatMinor(item.face_value_minor, item.currency) }),
      "wallet-demand-value",
    ),
  );
  el.appendChild(text("p", stateWord(item.state), "wallet-demand-state"));
  el.appendChild(answerBy(item.answer_by_secs));
  if (item.note?.text) {
    el.appendChild(text("p", item.note.text, "wallet-demand-note"));
  }
  if (item.decline_send_state) {
    el.appendChild(text("p", stateWord(item.decline_send_state), "wallet-demand-decline-state"));
  }
  if (item.state === "received" || item.state === "unanswered") {
    const actions = document.createElement("div");
    actions.className = "wallet-demand-actions";
    answerWithQuote(item, actions, refresh);
    declineDemand(item, actions, refresh);
    el.appendChild(actions);
  }
  return el;
}

function drawList(
  host: HTMLElement,
  title: string,
  items: HTMLElement[],
  className: string,
): void {
  host.appendChild(text("h3", title));
  const list = document.createElement("div");
  list.className = `wallet-demand-list ${className}`;
  if (items.length === 0) {
    list.appendChild(text("p", t("eep-wallet-empty"), "wallet-empty"));
  }
  for (const item of items) list.appendChild(item);
  host.appendChild(list);
}

/// Draws "My requests" and "Requests to answer" into `host`, replacing what
/// was there. The same function is the refresh after a quote or a decline.
export async function renderDemandSections(host: HTMLElement): Promise<void> {
  host.replaceChildren();
  let data: DemandList;
  try {
    data = await call<DemandList>("demand.list");
  } catch (err) {
    host.appendChild(text("p", errText(err), "wallet-error"));
    return;
  }
  const refresh = () => renderDemandSections(host);
  drawList(host, t("demand-wallet-sent"), (data.sent ?? []).map(renderSentItem), "wallet-demand-sent");
  drawList(
    host,
    t("demand-wallet-received"),
    (data.received ?? []).map((item) => renderReceivedItem(item, refresh)),
    "wallet-demand-received",
  );
}
