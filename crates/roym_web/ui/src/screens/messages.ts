import { canRetry, messageStateWord } from "../chat/message_state";
import { messageLang, messageText } from "../chat/message_text";
import { askOnce } from "../chat/first_message";
import {
  loadForwardSettings,
  modeControl,
  signingRefusalActions,
  type ForwardMode,
} from "../chat/forward_mode";
import {
  forwardActions,
  forwardLine,
  forwardNote,
  forwardTag,
  plainTag,
  type ForwardView,
} from "../chat/forward_view";
import {
  parseRecordForward,
  recordForwardBlock,
  RECORD_FORWARD_CONTENT_TYPE,
} from "../chat/record_forward";
import { questionCardSlot, questionNotice } from "../contacts/question_slot";
import { errText, field, refiller, text } from "../dom";
import { eepLimitNotice } from "../deals/eep_limit";
import { currentLanguage, t } from "../i18n/i18n";
import { languageList } from "../i18n/language_list";
import { languageName, textLangSelect } from "../i18n/text_lang";
import { onFeed } from "../events";
import { readDealWatches } from "../reputation/deal_watches";
import { showSlot } from "../reputation/show_slot";
import { senderOf, signerLine } from "../reputation/signer_line";
import { viewSlot } from "../reputation/view_slot";
import { homeNoticeSlot } from "../reputation/home_notice_slot";
import { call, refusalCode, RpcError } from "../rpc";
import { whoami } from "../session/login";
import { renderSetup } from "./setup";
import { renderCard } from "../cards/render";
import { renderRefusedCard } from "../cards/refused";
import { type SearchMatch, searchHits } from "./message_search";
import { waitingRedraw } from "./thread_redraw";
import { threadCards } from "./thread_cards";
import { categoryPicker } from "../taxonomy/category_picker";
import type { MessagesInitialState, RequestPreFill } from "../navigation";
import { pollComposer } from "../widgets/composer";
import { renderWidget } from "../widgets/render";
import {
  WIDGET_ANSWER_CONTENT_TYPE,
  WIDGET_CONTENT_TYPE,
  widgetPrompt,
  type WidgetView,
} from "../widgets/view";
import {
  cardAgreementId,
  computeNewestAgreementCardMap,
  computeNewestQuoteMap,
  computeNewestRequestMap,
  isQuoteSuperseded,
  isSkippedRepeatCard,
  newestVersionMap,
} from "./thread_enquiry";
import { renderVersionSummary, versionSummary, type DealTerms, type Role } from "../deals/version_summary";
import { renderAgreementPanel } from "../deals/agreement_panel";

/// Things the person has started inside a thread. A redraw from the event
/// feed waits until they are gone, so it never throws away typed text. An
/// element inside the thread that holds the person's input belongs here.
export const OPEN_WORK = ".quote-form, .decline-dialog, .delete-dialog, .accept-mt-box, .settle-dialog, .close-list, .forward-mode-dialog, .forward-picker, .quote-limit-editor, .outcome-form, .contact-begun, .show-form";

interface ConversationRow {
  id: string;
  kind?: "direct" | "group";
  peer_address: string;
  peer_person_did?: string;
  last_activity_ms: number;
  message_count: number;
}

export type MessageState = "pending" | "deposited" | "delivered" | "failed";

interface MessageRow {
  id: string;
  conversation: string;
  author: string;
  direction: "incoming" | "outgoing";
  sender_timestamp_ms: number;
  content_type: string;
  body_encoding: "utf8" | "base64";
  body?: string;
  state: MessageState;
  last_error?: string;
  refused?: string | null;
  restored?: boolean;
  deleted_at_secs?: number;
  languages?: string[];
  forward?: ForwardView;
}

export interface CardRow {
  message_id: string;
  conversation: string;
  direction: "incoming" | "outgoing";
  sender_timestamp_ms: number;
  card_type: string;
  version: number;
  known: boolean;
  verified: boolean;
  expired: boolean;
  reason?: string;
  issuer?: string;
  record_id?: string;
  data?: {
    enquiry_id?: string;
    enquiry_record_id?: string;
    sequence?: number;
    counterparty_did?: string;
    terms?: {
      lang?: string;
      quote_expires_at_secs?: number;
      [key: string]: unknown;
    };
    quote_expires_at_secs?: number;
    [key: string]: unknown;
  };
  stored_at_secs: number;
  repeat?: boolean;
  declined?: boolean;
  version_count?: number;
  deal_state?: string;
  agreement_payee?: string;
  agreement_payment_methods?: string[];
}

export async function renderMessages(
  container: HTMLElement,
  currentDid?: string,
  initial?: MessagesInitialState,
) {
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "messages-screen";
  container.appendChild(box);

  const initialConvId = initial?.conversationId;
  const initialPreFill = initial?.preFill;

  box.append(text("h2", t("messages-title")), questionNotice());

  const myDid = currentDid || (await whoami())?.person_did || "";

  const renewSigning = () => {
    void renderSetup(container, () => renderMessages(container, myDid));
  };

  const layout = document.createElement("div");
  layout.className = "messages-layout";
  const listPane = document.createElement("div");
  listPane.className = "conversation-list";
  const threadPane = document.createElement("div");
  threadPane.className = "conversation-thread";
  layout.append(listPane, threadPane);
  box.appendChild(layout);

  // --- Start a new conversation -------------------------------------------
  const openRow = document.createElement("div");
  openRow.className = "open-conversation";
  const openInput = document.createElement("input");
  openInput.placeholder = t("messages-open-placeholder");
  openInput.className = "open-conversation-input";
  const openBtn = text("button", t("messages-open-button"), "button") as HTMLButtonElement;
  const openErr = text("p", "", "open-error");
  openBtn.onclick = async () => {
    openErr.textContent = "";
    const v = openInput.value.trim();
    if (!v) return;
    openBtn.disabled = true;
    try {
      const res = await call<{ conversation_id: string }>("conversation.open", { address: v });
      openInput.value = "";
      await reloadList(res.conversation_id);
    } catch (err) {
      openErr.textContent = t("messages-open-failed", { detail: errText(err) });
    }
    openBtn.disabled = false;
  };
  openRow.append(openInput, openBtn, openErr);
  listPane.appendChild(openRow);

  // --- Search -----------------------------------------------------------
  const searchRow = document.createElement("div");
  searchRow.className = "message-search";
  const searchInput = document.createElement("input");
  searchInput.placeholder = t("messages-search-placeholder");
  searchInput.className = "message-search-input";
  const searchBtn = text("button", t("messages-search-button"), "button") as HTMLButtonElement;
  const searchResults = document.createElement("div");
  searchResults.className = "search-results";
  const fillSearch = refiller(searchResults, async (into: DocumentFragment, q: string) => {
    if (!q) return;
    try {
      const res = await call<{ matches: SearchMatch[] }>("conversation.search", { query: q, kind: "direct" });
      const hits = searchHits(res.matches, q);
      if (hits.length === 0) {
        into.appendChild(text("p", t("messages-search-empty"), "search-empty"));
        return;
      }
      for (const h of hits) {
        const item = document.createElement("div");
        item.className = "search-hit";
        const snip = text("div", h.snippet, "snippet") as HTMLElement;
        snip.setAttribute("lang", messageLang(h.languages ?? []));
        item.appendChild(snip);
        item.onclick = () => reloadList(h.conversation);
        into.appendChild(item);
      }
    } catch (err) {
      into.appendChild(text("p", t("messages-search-failed", { detail: errText(err) })));
    }
  });
  searchBtn.onclick = () => void fillSearch(searchInput.value.trim());
  searchRow.append(searchInput, searchBtn);
  listPane.append(searchRow, searchResults);

  // --- The list ---------------------------------------------------------
  const listItems = document.createElement("div");
  listItems.className = "conversation-items";
  listPane.appendChild(listItems);

  let activeConvId: string | null = null;
  let activeFillHistory: (() => Promise<void>) | null = null;
  let reloadSeq = 0;
  let latestListRun: Promise<ConversationRow[] | undefined> | null = null;

  const onThreadActive = (convId: string, fill: () => Promise<void>) => {
    activeConvId = convId;
    activeFillHistory = fill;
  };

  // Resolves to the rows when this run drew the list, else `undefined` (the
  // load failed, or a newer run replaced this one).
  const fillList = refiller(listItems, async (into: DocumentFragment, select?: string) => {
    let rows: ConversationRow[] = [];
    try {
      const res = await call<{ conversations: ConversationRow[] }>("conversation.list", { kind: "direct" });
      rows = res.conversations;
    } catch (err) {
      into.appendChild(text("p", t("common-load-failed", { detail: errText(err) })));
      return undefined;
    }
    if (rows.length === 0) {
      into.appendChild(text("p", t("messages-conversations-empty"), "conversations-empty"));
      return rows;
    }
    const currentSelect = select ?? activeConvId ?? undefined;
    for (const r of rows) {
      const row = document.createElement("div");
      row.className = "conversation-item";
      if (r.id === currentSelect) row.classList.add("selected");
      row.appendChild(text("div", r.peer_person_did || r.peer_address, "peer-label"));
      row.appendChild(
        text("div", t("messages-count", { count: r.message_count }), "count-label"),
      );
      row.onclick = () => {
        activeConvId = r.id;
        ++reloadSeq;
        listItems.querySelectorAll(".conversation-item").forEach((el) => el.classList.remove("selected"));
        row.classList.add("selected");
        void renderThread(threadPane, r, myDid, onThreadActive, undefined, renewSigning);
      };
      into.appendChild(row);
    }
    return rows;
  });

  const runFillList = (select?: string) => {
    const run = fillList(select);
    latestListRun = run;
    return run;
  };

  async function reloadList(select?: string, preFill?: RequestPreFill) {
    const mine = ++reloadSeq;
    if (select) activeConvId = select;
    let run = runFillList(select ?? activeConvId ?? undefined);
    let rows = await run;
    while (rows === undefined && latestListRun !== run && mine === reloadSeq) {
      run = latestListRun!;
      rows = await run;
    }
    if (mine !== reloadSeq || rows === undefined) {
      return;
    }
    if (rows.length === 0) {
      activeConvId = null;
      activeFillHistory = null;
      paneThreadSeq.set(threadPane, (paneThreadSeq.get(threadPane) ?? 0) + 1);
      threadPane.replaceChildren();
      return;
    }
    const target = select
      ? rows.find((r) => r.id === select)
      : (activeConvId ? rows.find((r) => r.id === activeConvId) : rows[0]);
    if (target) {
      await renderThread(
        threadPane,
        target,
        myDid,
        onThreadActive,
        target.id === select ? preFill : undefined,
        renewSigning,
      );
    }
  }

  const removeFeed = onFeed(async (event) => {
    if (!box.isConnected) {
      removeFeed();
      return;
    }
    if ("reload" in event && event.reload) {
      if (activeFillHistory) {
        await activeFillHistory();
      }
      if (!activeConvId) {
        await reloadList();
      } else {
        await runFillList(activeConvId);
      }
      return;
    }
    if ("kind" in event) {
      if (activeConvId && event.subject === activeConvId && activeFillHistory) {
        await activeFillHistory();
      }
      const hasConv =
        event.kind.startsWith("conversation.") ||
        ("kinds" in event && Boolean(event.kinds?.some((k) => k.startsWith("conversation."))));
      if (hasConv) {
        if (!activeConvId) {
          await reloadList();
        } else {
          await runFillList(activeConvId);
        }
      }
    }
  });

  await reloadList(initialConvId, initialPreFill);
}

const paneThreadSeq = new WeakMap<HTMLElement, number>();

async function renderThread(
  pane: HTMLElement,
  conv: ConversationRow,
  myDid: string,
  onActive?: (convId: string, fill: () => Promise<void>) => void,
  preFill?: RequestPreFill,
  renewSigning?: () => void,
) {
  const seq = (paneThreadSeq.get(pane) ?? 0) + 1;
  paneThreadSeq.set(pane, seq);
  const isCurrent = () => paneThreadSeq.get(pane) === seq;

  pane.replaceChildren();
  pane.appendChild(text("h3", conv.peer_person_did || conv.peer_address));

  const messagesHost = document.createElement("div");
  messagesHost.className = "thread-messages";
  pane.appendChild(messagesHost);

  // --- Compose message row --------------------------------------------------
  const composeRow = document.createElement("div");
  composeRow.className = "compose-row";
  const composeInput = document.createElement("input");
  composeInput.placeholder = t("messages-compose-placeholder");
  composeInput.className = "compose-input";
  const sendBtn = text("button", t("messages-send-button"), "button") as HTMLButtonElement;
  const composeErr = text("div", "", "compose-error");
  const forwardSettings = await loadForwardSettings();
  if (!isCurrent()) {
    return;
  }
  const mode = modeControl(forwardSettings.default_mode, false);

  const langList = languageList(
    "messages",
    3,
    [currentLanguage()],
    {
      add: t("messages-languages-add"),
      moveUp: t("messages-languages-move-up"),
      remove: t("messages-languages-remove"),
    },
    t("messages-languages-label"),
  );

  sendBtn.onclick = async () => {
    composeErr.replaceChildren();
    composeErr.textContent = "";
    const body = composeInput.value;
    if (!body.trim()) return;
    sendBtn.disabled = true;
    const send = async (forwardMode: ForwardMode) => {
      await call("conversation.send", {
        conversation: conv.id,
        body: composeInput.value,
        languages: langList.value(),
        forward_mode: forwardMode,
      });
      composeInput.value = "";
      mode.reset();
      await redraw.now();
    };
    try {
      const chosen = await askOnce(pane);
      if (chosen) mode.setDefault(chosen);
      await send(chosen ?? mode.value());
    } catch (err) {
      composeErr.textContent = t("messages-send-failed", { detail: errText(err) });
      const actions = signingRefusalActions(
        err,
        () => {
          composeErr.textContent = "";
          void send("not-forwardable").catch((e) => {
            composeErr.textContent = t("messages-send-failed", { detail: errText(e) });
          });
        },
        () => renewSigning?.(),
      );
      if (actions) composeErr.appendChild(actions);
    }
    sendBtn.disabled = false;
  };
  const langField = document.createElement("div");
  langField.className = "field";
  langField.append(text("span", t("messages-languages-label")), langList.root);

  const pollComp = pollComposer({
    conversation: conv.id,
    languages: () => langList.value(),
    onSent: () => redraw.now(),
  });

  composeRow.append(composeInput, sendBtn, mode.root, pollComp.button, composeErr, langField);
  pane.append(composeRow, pollComp.form);
  // Only a direct chat can carry a shown record.
  if (conv.kind !== "group") {
    const show = showSlot(conv.id, () => redraw.now());
    composeRow.appendChild(show.button);
    pane.appendChild(show.host);
  }

  const readCards = threadCards(conv.id, () => void redraw.later());

  const fillThread = async (into: DocumentFragment) => {
    if (!isCurrent()) {
      return;
    }
    const { cards: allCards, failure: cardsFailure } = await readCards();
    const cardMap = new Map(allCards.map((card) => [card.message_id, card]));

    const newestRequestMap = computeNewestRequestMap(allCards);
    const newestQuoteMap = computeNewestQuoteMap(allCards);

    let messages: MessageRow[] = [];
    try {
      const res = await call<{ messages: MessageRow[] }>("conversation.history", {
        conversation: conv.id,
      });
      messages = res.messages;
    } catch (err) {
      into.appendChild(text("p", t("messages-load-failed", { detail: errText(err) })));
      return;
    }

    const loadedMessageIds = new Set(messages.map((m) => m.id));
    const newestAgreementCardMap = computeNewestAgreementCardMap(allCards, loadedMessageIds);
    await readDealWatches([...newestAgreementCardMap.keys()]);

    let forwardContacts: Map<string, string> | undefined;
    if (messages.some((m) => m.forward)) {
      try {
        const contacts =
          await call<Array<{ person_did: string; display_name?: string }>>("contacts.list", {});
        forwardContacts = new Map();
        for (const c of contacts) {
          if (c.person_did) forwardContacts.set(c.person_did, c.display_name || "");
        }
      } catch {
        // A name is a courtesy; the full DID stays in the tooltip.
      }
    }

    const widgetIds = messages
      .filter((m) => m.content_type === WIDGET_CONTENT_TYPE && m.deleted_at_secs == null)
      .map((m) => m.id);
    const widgetMap = new Map<string, WidgetView>();
    let widgetListError: string | null = null;
    if (widgetIds.length > 0) {
      try {
        const res = await call<{ widgets: WidgetView[] }>("widget.list", {
          conversation: conv.id,
          widget_ids: widgetIds,
        });
        if (res?.widgets) {
          for (const w of res.widgets) {
            widgetMap.set(w.widget_id, w);
          }
        }
      } catch (err) {
        widgetListError = errText(err);
      }
    }

    if (widgetListError) {
      into.appendChild(text("p", widgetListError, "widget-list-error error-text"));
    }
    if (cardsFailure) {
      into.appendChild(cardsFailure);
    }

    for (const m of messages) {
      if (m.content_type === "application/vnd.roym.card+json") {
        // A card that was not read is left out. It must not be called unverified.
        const unread = cardsFailure !== undefined && !cardMap.has(m.id);
        if (unread || isSkippedRepeatCard(cardMap.get(m.id), newestAgreementCardMap)) continue;
      }
      into.appendChild(
        messageElement(
          m,
          cardMap,
          allCards,
          newestRequestMap,
          newestQuoteMap,
          conv.id,
          myDid,
          redraw.now,
          widgetMap,
          () => langList.value(),
          (id) => messages.find((x) => x.id === id)?.restored === true,
          newestAgreementCardMap,
          forwardContacts,
          conv.peer_person_did,
        ),
      );
    }
  };

  const redraw = waitingRedraw(messagesHost, fillThread, OPEN_WORK, isCurrent);
  renderRequestSection(pane, conv, redraw.now, preFill);
  onActive?.(conv.id, redraw.later);
  await redraw.now();
}

function renderRequestSection(
  pane: HTMLElement,
  conv: ConversationRow,
  redrawNow: () => Promise<void>,
  preFill?: RequestPreFill,
) {
  const requestSection = document.createElement("div");
  requestSection.className = "send-request-section";

  const toggleReqBtn = text("button", t("request-toggle-button"), "button toggle-request-form") as HTMLButtonElement;
  requestSection.appendChild(toggleReqBtn);

  const reqForm = document.createElement("div");
  reqForm.className = "request-form";
  reqForm.style.display = preFill ? "block" : "none";

  const descInput = document.createElement("textarea");
  descInput.placeholder = t("request-description-placeholder");
  descInput.className = "request-desc-input";
  if (preFill?.description) {
    descInput.value = preFill.description;
  }

  const catsPicker = categoryPicker({
    className: "request-cats-input",
    max: 8,
    selected: preFill?.categories,
  });

  const reqLang = textLangSelect("request-text-lang", currentLanguage());

  const listingInput = document.createElement("input");
  listingInput.placeholder = t("request-listing-placeholder");
  listingInput.className = "request-listing-input";
  if (preFill?.listingId) {
    listingInput.value = preFill.listingId;
  }

  // The person signs the text they read: the same string is drawn here and
  // sent with the request.
  const dataUseNotice = t("request-data-use-notice");
  const noticeP = text("p", dataUseNotice, "data-use-notice");

  const submitReqBtn = text("button", t("request-submit-button"), "button send-request-button") as HTMLButtonElement;
  const reqErr = text("p", "", "request-form-error");

  toggleReqBtn.onclick = () => {
    reqForm.style.display = reqForm.style.display === "none" ? "block" : "none";
  };

  submitReqBtn.onclick = async () => {
    const desc = descInput.value.trim();
    if (!desc) {
      reqErr.textContent = t("request-description-required");
      return;
    }
    submitReqBtn.disabled = true;
    reqErr.textContent = "";
    try {
      const categories = catsPicker.codes();
      await call("enquiry.set", {
        conversation: conv.id,
        description: {
          lang: reqLang.value,
          text: desc,
        },
        categories,
        intent_id: listingInput.value.trim() || undefined,
        ...(preFill?.foundAt ? { found_at: preFill.foundAt } : {}),
        data_use_notice: dataUseNotice,
      });
      descInput.value = "";
      catsPicker.clear();
      listingInput.value = "";
      reqForm.style.display = "none";
      await redrawNow();
    } catch (err) {
      reqErr.textContent = t("request-send-failed", { detail: errText(err) });
    } finally {
      submitReqBtn.disabled = false;
    }
  };

  reqForm.append(descInput, field(t("request-text-language"), reqLang), catsPicker.root, listingInput, noticeP, submitReqBtn, reqErr);
  requestSection.appendChild(reqForm);
  pane.appendChild(requestSection);
}

export { computeNewestQuoteMap, computeNewestRequestMap, isQuoteSuperseded, newestVersionMap };

/** What a sender is told when the other side turned a delivered message away. */
/** A short explanation for a state word that needs one, else null. */
export function stateHint(state: MessageState): string | null {
  return state === "deposited"
    ? t("messages-state-hint-deposited")
    : null;
}

export function refusalText(reason: string): string {
  if (reason === "rate-limited") {
    return t("messages-refused-rate-limited");
  }
  return t("messages-refused-other", { reason });
}

function attachQuoteHistorySummary(
  wrap: HTMLElement,
  cardEl: HTMLElement,
  cardRow: CardRow,
  quoteData: unknown,
  newestQuoteMap?: Map<string, string>,
) {
  const quoteId = (cardRow.data as Record<string, unknown> | undefined)?.quote_id as string | undefined;
  const isNewest = !newestQuoteMap || !quoteId || !cardRow.record_id || newestQuoteMap.get(quoteId) === cardRow.record_id;
  if (cardRow.card_type === "quote" && isNewest && (cardRow.version_count ?? 1) > 1 && quoteId) {
    const role = ((quoteData as Record<string, unknown>)?.role ?? "counterparty") as Role;
    void (async () => {
      try {
        const hist = await call<{ versions: Array<{ record_id: string; terms: DealTerms }> }>(
          "quote.history",
          { quote_id: quoteId },
        );
        if (hist?.versions && hist.versions.length > 1) {
          const first = hist.versions[0].terms;
          const latest = hist.versions[hist.versions.length - 1].terms;
          const curr = (quoteData as Record<string, unknown>)?.terms
            ? ((quoteData as Record<string, unknown>).terms as { currency?: string }).currency ?? "INR"
            : "INR";
          const summary = versionSummary(first, latest, role);
          const summaryEl = renderVersionSummary(summary, curr);
          if (!wrap.querySelector(".quote-changes-summary")) {
            wrap.insertBefore(summaryEl, cardEl);
          }
        }
      } catch (err) {
        if (!wrap.querySelector(".quote-changes-error")) {
          const errEl = text("p", t("quote-history-failed", { detail: errText(err) }), "quote-changes-error error-text");
          wrap.insertBefore(errEl, cardEl);
        }
      }
    })();
  }
}

function renderCardMessage(
  wrap: HTMLElement,
  m: MessageRow,
  cardMap: Map<string, CardRow>,
  allCards: CardRow[],
  newestRequestMap: Map<string, string>,
  newestQuoteMap: Map<string, string>,
  convId: string,
  myDid: string,
  refresh: () => Promise<void>,
  newestAgreementCardMap?: Map<string, string>,
  peerDid?: string,
): void {
  const cardRow = cardMap.get(m.id);
  if (isSkippedRepeatCard(cardRow, newestAgreementCardMap)) {
    wrap.style.display = "none";
    return;
  }
  if (!cardRow) {
    wrap.appendChild(renderRefusedCard("card", 1, t("messages-unfiled-card")));
    return;
  }
  if (cardRow.known && cardRow.verified) {
    const quoteData =
      cardRow.card_type === "quote"
        ? {
            ...(cardRow.data as Record<string, unknown> | undefined),
            version_number: cardRow.version_count,
            role: !myDid || cardRow.data?.counterparty_did === myDid ? "counterparty" : "quote-author",
          }
        : cardRow.data;
    const cardEl = renderCard({
      type: cardRow.card_type,
      version: cardRow.version,
      data: quoteData,
      agreement_payee: cardRow.agreement_payee,
      agreement_payment_methods: cardRow.agreement_payment_methods,
    });
    wrap.appendChild(cardEl);
    attachQuoteHistorySummary(wrap, cardEl, cardRow, quoteData, newestQuoteMap);
  } else if (cardRow.known && !cardRow.verified) {
    wrap.appendChild(renderRefusedCard(cardRow.card_type, cardRow.version, cardRow.reason));
  } else {
    wrap.appendChild(renderCard({ type: cardRow.card_type, version: cardRow.version, data: {} }));
  }

  // Check if quote answers an earlier version of the request
  if (isQuoteSuperseded(cardRow, allCards, newestRequestMap)) {
    const supP = document.createElement("p");
    supP.className = "quote-superseded-notice";
    supP.textContent = t("quote-superseded-notice");
    wrap.appendChild(supP);
  }

  // Render contextual card action buttons
  const foundAt = foundAtOf(cardRow, allCards);
  renderCardActions(
    wrap,
    cardRow,
    convId,
    myDid,
    refresh,
    newestQuoteMap,
    peerDid,
    foundAt,
    allCards,
  );

  // Render agreement panel below newest card of agreement
  const agrId = cardAgreementId(cardRow);
  if (agrId && newestAgreementCardMap?.get(agrId) === m.id) {
    wrap.appendChild(renderAgreementPanel(agrId, myDid, refresh));
  }
}

function renderMessageBody(
  wrap: HTMLElement,
  m: MessageRow,
  convId: string,
  refresh: () => Promise<void>,
  widgetMap?: Map<string, WidgetView>,
  languages?: () => string[],
  isRestored?: (messageId: string) => boolean,
): void {
  if (m.deleted_at_secs != null) {
    wrap.appendChild(text("span", t("messages-message-deleted"), "message-body deleted"));
  } else if (m.content_type === WIDGET_CONTENT_TYPE) {
    const view = widgetMap?.get(m.id);
    if (view) {
      wrap.appendChild(renderWidget(view, { conversation: convId, refresh, languages, isRestored }));
    } else {
      const promptText = widgetPrompt(m.body) ?? t("messages-no-body");
      const nodes = messageText(promptText, m.languages ?? [], "span", {
        translatable: m.direction === "incoming",
      });
      wrap.append(...nodes);
    }
  } else if (m.body_encoding === "utf8") {
    const nodes = messageText(m.body ?? t("messages-no-body"), m.languages ?? [], "span", {
      translatable: m.direction === "incoming",
    });
    wrap.append(...nodes);
  } else {
    wrap.appendChild(text("span", m.body ?? t("messages-no-body"), "message-body"));
  }
}

function renderMessageActions(wrap: HTMLElement, m: MessageRow, refresh: () => Promise<void>): HTMLElement {
  const actions = document.createElement("div");
  actions.className = "message-actions";

  // A deleted or restored message is never offered for sending again; the
  // service refuses both.
  if (canRetry(m)) {
    const retryBtn = text("button", t("messages-retry-button"), "button retry-message") as HTMLButtonElement;
    retryBtn.onclick = async () => {
      retryBtn.disabled = true;
      try {
        await call("conversation.retry", { message_id: m.id });
        await refresh();
      } catch {
        retryBtn.disabled = false;
      }
    };
    actions.appendChild(retryBtn);
  }

  if (m.deleted_at_secs == null) {
    const deleteBtn = text("button", t("messages-delete-button"), "button delete-message") as HTMLButtonElement;
    deleteBtn.onclick = () => openDeleteDialog(wrap, m, refresh);
    actions.appendChild(deleteBtn);
  }

  return actions;
}

export function messageElement(
  m: MessageRow,
  cardMap: Map<string, CardRow>,
  allCards: CardRow[],
  newestRequestMap: Map<string, string>,
  newestQuoteMap: Map<string, string>,
  convId: string,
  myDid: string,
  refresh: () => Promise<void>,
  widgetMap?: Map<string, WidgetView>,
  languages?: () => string[],
  isRestored?: (messageId: string) => boolean,
  newestAgreementCardMap?: Map<string, string>,
  forwardContacts?: Map<string, string>,
  peerDid?: string,
): HTMLElement {
  const wrap = document.createElement("div");
  wrap.className = `message message-${m.direction}`;
  wrap.dataset.state = m.state;

  if (m.content_type === WIDGET_ANSWER_CONTENT_TYPE) {
    wrap.style.display = "none";
    return wrap;
  }

  if (m.content_type === "application/vnd.roym.card+json") {
    renderCardMessage(
      wrap,
      m,
      cardMap,
      allCards,
      newestRequestMap,
      newestQuoteMap,
      convId,
      myDid,
      refresh,
      newestAgreementCardMap,
      peerDid,
    );
  } else if (m.content_type === RECORD_FORWARD_CONTENT_TYPE) {
    const body = parseRecordForward(m.body);
    if (body) {
      wrap.appendChild(recordForwardBlock(body));
    } else {
      wrap.appendChild(text("p", t("record-forward-unreadable"), "record-forward-unreadable"));
    }
  } else {
    renderMessageBody(wrap, m, convId, refresh, widgetMap, languages, isRestored);
  }

  const line = forwardLine(m.forward, forwardContacts);
  if (line) wrap.appendChild(line);
  const note = forwardNote(m.forward);
  if (note) wrap.appendChild(note);
  const tag = forwardTag(m) ?? plainTag(m);
  if (tag) wrap.appendChild(tag);

  // The state word is exactly what the API returned -- never inferred, and
  // "delivered" is never shown until the service says so.
  const stateSpan = text("span", messageStateWord(m.state), `message-state state-${m.state}`);
  const hint = stateHint(m.state);
  if (hint) {
    stateSpan.title = hint;
  }
  wrap.appendChild(stateSpan);
  if (m.refused) {
    wrap.appendChild(text("span", refusalText(m.refused), "message-refused"));
  }
  if (m.state === "failed" && m.last_error) {
    wrap.appendChild(text("span", m.last_error, "message-error"));
  }

  wrap.appendChild(renderMessageActions(wrap, m, refresh));
  const forward = forwardActions(m, refresh);
  if (forward) wrap.appendChild(forward);
  return wrap;
}

/// What the person has on screen for a quote card: the language of the
/// version, and whether it is a machine translation. The card's text
/// element says so (`recordText`); a card with none drawn is read as its
/// original.
function shownVersion(wrap: HTMLElement, card: CardRow): { lang: string; viaMt: boolean } {
  const shown = wrap.querySelector<HTMLElement>("[data-shown-lang]");
  if (shown === null) return { lang: card.data?.terms?.lang ?? "", viaMt: false };
  return { lang: shown.dataset.shownLang ?? "", viaMt: shown.dataset.shownVia === "machine" };
}

/// The warning before an acceptance of terms the person read through
/// machine translation, with a button to go on and one to stop.
function mtWarning(card: CardRow, accept: () => Promise<void>): HTMLElement {
  const box = document.createElement("div");
  box.className = "accept-mt-box";
  box.appendChild(
    text(
      "p",
      t("messages-accept-mt-warning", { language: languageName(card.data?.terms?.lang ?? "") }),
      "accept-mt-warning",
    ),
  );
  const confirmBtn = text("button", t("messages-accept-mt-confirm"), "button accept-mt-confirm") as HTMLButtonElement;
  confirmBtn.onclick = () => {
    box.remove();
    void accept();
  };
  const cancelBtn = text("button", t("common-cancel"), "button accept-mt-cancel") as HTMLButtonElement;
  cancelBtn.onclick = () => box.remove();
  box.append(confirmBtn, cancelBtn);
  return box;
}


/// The owner's side of an as-listed enquiry: the reason it waits, and a
/// Confirm button when a person can answer it.
async function agreeAsListedOffer(
  wrap: HTMLElement,
  card: { record_id?: string },
  listingId: string,
  refresh: () => Promise<void>,
): Promise<void> {
  if (!listingId || !card.record_id) return;
  let status: {
    instant_cap?: number;
    waiting?: Array<{ enquiry_record_id: string; reason: string }>;
  };
  try {
    status = await call("deal.as-listed-status", { intent_id: listingId });
  } catch {
    // This node's owner did not issue the offering, so there is nothing to
    // answer here. The counterparty answers it through its own tap screen.
    return;
  }
  const reason = status.waiting?.find((w) => w.enquiry_record_id === card.record_id)?.reason;
  if (!reason) return;

  wrap.appendChild(text("p", asListedReasonText(reason, status.instant_cap ?? 0), "as-listed-waiting"));
  if (!["confirm-first", "cap-reached", "counterparty-holds-one"].includes(reason)) return;

  const confirmBtn = text("button", t("as-listed-confirm-button"), "button as-listed-confirm-button") as HTMLButtonElement;
  const confirmErr = text("p", "", "as-listed-confirm-error");
  confirmBtn.onclick = async () => {
    confirmBtn.disabled = true;
    confirmErr.textContent = "";
    try {
      await call("quote.from-offering", { enquiry_record_id: card.record_id });
      await refresh();
    } catch (err) {
      confirmBtn.disabled = false;
      confirmErr.textContent = t("common-save-failed", { detail: errText(err) });
    }
  };
  wrap.append(confirmBtn, confirmErr);
}

/// Why the offering waits, as the owner sees it.
function asListedReasonText(reason: string, cap: number): string {
  switch (reason) {
    case "confirm-first":
      return t("as-listed-waiting-confirm");
    case "answer-in-progress":
      return t("as-listed-answer-in-progress");
    case "cap-reached":
      return t("as-listed-cap-reached", { cap: String(cap) });
    case "counterparty-holds-one":
      return t("as-listed-counterparty-holds-one");
    case "signing-not-ready":
      return t("as-listed-signing-not-ready");
    case "slot-check-failed":
      return t("as-listed-slot-check-failed");
    case "accept-failed":
      return t("as-listed-accept-failed");
    default:
      return t("as-listed-not-complete");
  }
}

function renderEnquiryActions(
  wrap: HTMLElement,
  card: CardRow,
  convId: string,
  myDid: string,
  refresh: () => Promise<void>,
  peerDid?: string,
) {
  const notIssuedByMe = card.direction === "incoming" || (myDid && card.issuer !== myDid);
  if (!notIssuedByMe) return;

  // Where the enquiry says it was found is the sender's word, so the view does
  // not read that exchange.
  if (card.direction === "incoming") {
    wrap.appendChild(
      viewSlot({ subject: card.issuer ?? "", place: `card:${card.message_id}` }),
    );
  }

  const quoteBtn = text("button", t("quote-request-button"), "button quote-request-button") as HTMLButtonElement;
  quoteBtn.onclick = () => openQuoteForm(wrap, card, convId, refresh, undefined, myDid, peerDid);
  wrap.appendChild(quoteBtn);

  const data = card.data as Record<string, unknown> | undefined;
  if (data?.as_listed) {
    void agreeAsListedOffer(wrap, card, String(data.intent_id ?? ""), refresh);
  }
}

/// The exchange named in the enquiry that a quote answers, when that enquiry
/// says where the person found the offering.
function foundAtOf(card: CardRow, allCards: CardRow[]): string | undefined {
  const answers = card.data?.answers as { record_id?: string } | undefined;
  if (card.card_type !== "quote" || !answers?.record_id) return undefined;
  const enquiry = allCards.find(
    (c) => c.card_type === "enquiry" && c.record_id === answers.record_id,
  );
  return enquiry?.data?.found_at as string | undefined;
}

function renderCounterpartyQuoteActions(
  wrap: HTMLElement,
  card: CardRow,
  refresh: () => Promise<void>,
  foundAt?: string,
) {
  if (card.deal_state === "accepted") {
    wrap.appendChild(text("p", t("messages-waiting-for-other-side"), "quote-waiting-notice"));
    return;
  }
  wrap.append(
    homeNoticeSlot({
      homeExchange: card.data?.terms?.home_exchange as string | undefined,
      foundAt,
      otherDid: (card.data?.quote_author_did as string | undefined) ?? card.issuer ?? "",
    }),
    viewSlot({
      subject: (card.data?.quote_author_did as string | undefined) ?? card.issuer ?? "",
      place: `card:${card.message_id}`,
      foundAt,
    }),
  );
  const actionsDiv = document.createElement("div");
  actionsDiv.className = "quote-actions";

  const acceptBtn = text("button", t("messages-accept-button"), "button accept-quote-button") as HTMLButtonElement;
  const acceptErr = text("p", "", "accept-quote-error");
  const transferChecks = (
    card.data?.checks as
      | { transfers?: Array<{ commitment_id: string; result: string }> }
      | undefined
  )?.transfers ?? [];
  const blocked = transferChecks.some((c) => c.result !== "good");
  if (blocked) {
    acceptBtn.disabled = true;
    const notChecked = transferChecks.some((c) => c.result === "not-checked");
    if (notChecked) {
      const checkAgain = text(
        "button",
        t("transfer-check-not-checked"),
        "button quote-check-again-button",
      ) as HTMLButtonElement;
      checkAgain.onclick = async () => {
        checkAgain.disabled = true;
        try {
          await call("transaction.sync", { conversation: card.conversation });
          await refresh();
        } catch (err) {
          acceptErr.textContent = errText(err);
          checkAgain.disabled = false;
        }
      };
      actionsDiv.appendChild(checkAgain);
    } else {
      const refused = transferChecks.find((c) => c.result !== "good");
      if (refused) {
        acceptErr.textContent = t("transfer-check-refused", { reason: refused.result });
      }
    }
  }

  const sendAccept = async () => {
    acceptBtn.disabled = true;
    acceptErr.textContent = "";
    const viewed = shownVersion(wrap, card);
    try {
      await call("agreement.accept", {
        quote_record_id: card.record_id,
        ...(viewed.lang ? { viewed_lang: viewed.lang } : {}),
        viewed_via_mt: viewed.viaMt,
      });
      await refresh();
    } catch (err) {
      acceptBtn.disabled = false;
      const msg = err instanceof RpcError ? err.message : String(err);
      if (msg.includes("quote-expired") || msg.includes("expired")) {
        acceptErr.textContent = t("messages-quote-expired");
      } else if (err instanceof RpcError && refusalCode(err) === "extension-unknown") {
        acceptErr.textContent = t("messages-accept-extension-unknown");
      } else {
        acceptErr.textContent = t("messages-accept-failed", { detail: errText(err) });
      }
    }
  };

  acceptBtn.onclick = () => {
    if (!shownVersion(wrap, card).viaMt) {
      void sendAccept();
      return;
    }
    if (actionsDiv.querySelector(".accept-mt-box")) return;
    actionsDiv.appendChild(mtWarning(card, sendAccept));
  };

  const declineBtn = text("button", t("messages-decline-button"), "button decline-quote-button") as HTMLButtonElement;
  declineBtn.onclick = () => openDeclineDialog(wrap, card, refresh);

  const suggestBtn = text("button", t("deal-suggest-changes"), "button quote-suggest-changes-button") as HTMLButtonElement;
  suggestBtn.onclick = () => {
    const composeInput =
      document.querySelector<HTMLInputElement>(".compose-input") ||
      wrap.closest(".chat-pane")?.querySelector<HTMLInputElement>(".compose-input");
    if (composeInput) {
      const versionNumber = card.version_count ?? 1;
      const prefix = t("deal-suggest-prefix", { n: String(versionNumber) });
      composeInput.value = prefix.endsWith(" ") ? prefix : `${prefix} `;
      composeInput.focus();
      composeInput.scrollIntoView?.({ behavior: "smooth", block: "center" });
    }
  };

  actionsDiv.append(acceptBtn, declineBtn, suggestBtn, acceptErr);
  wrap.appendChild(actionsDiv);
}

function renderAuthorQuoteActions(
  wrap: HTMLElement,
  card: CardRow,
  convId: string,
  myDid: string,
  refresh: () => Promise<void>,
  peerDid?: string,
) {
  const actionsDiv = document.createElement("div");
  actionsDiv.className = "quote-actions";

  const newVersionBtn = text("button", t("deal-send-new-version"), "button quote-new-version-button") as HTMLButtonElement;
  newVersionBtn.onclick = () => openQuoteForm(wrap, card, convId, refresh, undefined, myDid, peerDid);

  actionsDiv.appendChild(newVersionBtn);
  wrap.appendChild(actionsDiv);
}

function renderQuoteActions(
  wrap: HTMLElement,
  card: CardRow,
  convId: string,
  myDid: string,
  refresh: () => Promise<void>,
  newestQuoteMap?: Map<string, string>,
  peerDid?: string,
  foundAt?: string,
) {
  const forMe = !!myDid && card.data?.counterparty_did === myDid;
  const isAuthor = !!myDid && (card.issuer === myDid || card.data?.quote_author_did === myDid);
  const nowSecs = Math.floor(Date.now() / 1000);
  const expSecs = card.data?.terms?.quote_expires_at_secs ?? card.data?.quote_expires_at_secs;
  const isExpired = card.expired || (expSecs !== undefined && nowSecs > expSecs);
  const isDeclined = card.declined === true;

  const quoteId = (card.data as Record<string, unknown> | undefined)?.quote_id as string | undefined;
  const isNewest = !newestQuoteMap || !quoteId || !card.record_id || newestQuoteMap.get(quoteId) === card.record_id;

  const dState = card.deal_state;
  const isEndedOrAgreed = dState
    ? ["agreed", "declined", "expired", "not-formed", "closed", "cancelled"].includes(dState)
    : isExpired || isDeclined;

  if (forMe && isNewest && !isEndedOrAgreed) {
    renderCounterpartyQuoteActions(wrap, card, refresh, foundAt);
  } else if (isAuthor && isNewest && !isEndedOrAgreed) {
    renderAuthorQuoteActions(wrap, card, convId, myDid, refresh, peerDid);
  }
  if ((forMe || isAuthor) && isNewest && !isEndedOrAgreed) {
    const notice = eepLimitNotice(card, myDid);
    if (notice) wrap.appendChild(notice);
  }
}

export function renderCardActions(
  wrap: HTMLElement,
  card: CardRow,
  convId: string,
  myDid: string,
  refresh: () => Promise<void>,
  newestQuoteMap?: Map<string, string>,
  peerDid?: string,
  foundAt?: string,
  chat: CardRow[] = [],
) {
  if (card.card_type === "enquiry" && card.verified) {
    renderEnquiryActions(wrap, card, convId, myDid, refresh, peerDid);
  }
  if (card.card_type === "quote" && card.verified) {
    renderQuoteActions(wrap, card, convId, myDid, refresh, newestQuoteMap, peerDid, foundAt);
  }
  if (card.card_type === "reputation-question" && card.verified) {
    wrap.appendChild(questionCardSlot(card));
  }
  const shown = card.card_type === "shown-deal" || card.card_type === "standing-card";
  if (shown && card.verified && card.direction === "incoming") {
    const subject = card.issuer ?? "";
    const sender = senderOf(card.issuer, chat);
    wrap.append(
      signerLine(subject, sender),
      viewSlot({ subject, place: `card:${card.message_id}`, sender }),
    );
  }
}

export function openDeclineDialog(anchor: HTMLElement, card: CardRow, refresh: () => Promise<void>) {
  const existing = anchor.querySelector(".decline-dialog");
  if (existing) existing.remove();

  const dialog = document.createElement("div");
  dialog.className = "decline-dialog";
  dialog.appendChild(text("p", t("messages-decline-note"), "decline-note"));

  const declineLang = textLangSelect("decline-text-lang", currentLanguage());

  const noteInput = document.createElement("input");
  noteInput.placeholder = t("messages-decline-note-placeholder");
  noteInput.className = "decline-note-input";

  const confirmBtn = text("button", t("messages-decline-confirm"), "button confirm-decline") as HTMLButtonElement;
  const cancelBtn = text("button", t("common-cancel"), "button cancel-decline") as HTMLButtonElement;
  const err = text("p", "", "decline-error");

  cancelBtn.onclick = () => dialog.remove();
  confirmBtn.onclick = async () => {
    confirmBtn.disabled = true;
    try {
      await call("deal.decline", {
        declines: card.record_id,
        note: noteInput.value.trim() || undefined,
        lang: declineLang.value || currentLanguage(),
      });
      await refresh();
    } catch (e) {
      err.textContent = t("messages-decline-failed", { detail: errText(e) });
      confirmBtn.disabled = false;
    }
  };

  dialog.append(field(t("request-text-language"), declineLang), noteInput, confirmBtn, cancelBtn, err);
  anchor.appendChild(dialog);
}

import {
  formatQuoteError,
  openQuoteForm,
  type QuoteFormError,
  type QuoteFormResult,
  readQuoteForm,
} from "../quote_form/form";

export {
  formatQuoteError,
  openQuoteForm,
  type QuoteFormError,
  type QuoteFormResult,
  readQuoteForm,
};

function openDeleteDialog(anchor: HTMLElement, m: MessageRow, refresh: () => Promise<void>) {
  const existing = anchor.querySelector(".delete-dialog");
  if (existing) existing.remove();

  const dialog = document.createElement("div");
  dialog.className = "delete-dialog";
  const isSent = m.direction === "outgoing";
  dialog.appendChild(text("p", isSent ? t("messages-delete-note-sent") : t("messages-delete-note-received"), "delete-note"));
  if (m.forward?.mode === "signed") {
    dialog.appendChild(text("p", t("messages-delete-signed-note"), "delete-signed-note"));
  }

  let askPeer = isSent;
  if (isSent) {
    const label = document.createElement("label");
    label.className = "ask-peer";
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = true;
    cb.onchange = () => {
      askPeer = cb.checked;
    };
    label.append(cb, text("span", t("messages-delete-ask-peer")));
    dialog.appendChild(label);
  }

  const confirmBtn = text("button", t("messages-delete-confirm"), "button confirm-delete") as HTMLButtonElement;
  const cancelBtn = text("button", t("common-cancel"), "button cancel-delete") as HTMLButtonElement;
  const err = text("p", "", "delete-error");
  cancelBtn.onclick = () => dialog.remove();
  confirmBtn.onclick = async () => {
    confirmBtn.disabled = true;
    try {
      await call("conversation.delete-message", { message_id: m.id, ask_peer: askPeer });
      await refresh();
    } catch (e) {
      err.textContent = t("messages-delete-failed", { detail: errText(e) });
      confirmBtn.disabled = false;
    }
  };
  dialog.append(confirmBtn, cancelBtn, err);
  anchor.appendChild(dialog);
}
