// The Matches tab: notifications from the node's inbox, grouped by the
// person's own intent, and the mutes that turn them off.

import { errText, refiller, text } from "../dom";
import { onFeed } from "../events";
import { currentLanguage, t } from "../i18n/i18n";
import { langAttr } from "../i18n/text_lang";
import { formatMinor } from "../money";
import { type ShopTabState, openTab } from "../navigation";
import { shownTitle } from "../screens/tap_terms";
import { call } from "../rpc";
import { appendWantBid, appendWantDetails } from "../exchanges/want_hit";
import type { MergedHit } from "../exchanges/search";
import { offeringPrice, readPayload, type Payload } from "../shop/payload";
import { priceWords } from "../shop/price";
import { shortAddress } from "../groups/words";

interface NotifyKey {
  want_id: string;
  offering_id: string;
  offering_record_id: string;
}

interface Notification {
  id: string;
  key: NotifyKey;
  role: "wanter" | "offerer" | string;
  own_intent_id: string;
  own_issuer: string;
  matched: string;
  source_exchange: string;
  caller: string;
  received_at_secs: number;
  valid_until_secs: number;
  seen: boolean;
}

interface ListAnswer {
  items?: Notification[];
  unseen?: number;
  next_after?: string;
}

interface WantPayload {
  description?: { lang: string; text: string };
  area?: unknown;
  window?: { earliest_secs: number; latest_secs: number };
  closes_at_secs?: number;
  gives?: unknown[];
  budget?: { currency: string; max_minor: number };
}

interface EnvelopePayload extends Payload {
  shop_address?: string;
  want?: WantPayload | null;
}

interface ParsedEnvelope {
  issuer: string;
  payload: EnvelopePayload;
}

interface OwnIntent extends ParsedEnvelope {
  envelope: string;
}

interface SourceRow {
  did: string;
  label: string;
}

type OwnResolution =
  | { kind: "shown"; own: OwnIntent | null }
  | { kind: "hidden" };

function parseEnvelope(raw: string): ParsedEnvelope | null {
  try {
    const parsed = JSON.parse(raw) as { issuer?: unknown };
    const payload = readPayload(raw) as EnvelopePayload | null;
    if (payload === null) return null;
    return {
      issuer: typeof parsed.issuer === "string" ? parsed.issuer : "",
      payload,
    };
  } catch {
    return null;
  }
}

function isHiddenOwn(item: Notification, own: OwnIntent): boolean {
  if (own.payload.status === "withdrawn") return true;
  if (item.role !== "wanter") return false;
  const closes = own.payload.want?.closes_at_secs;
  return typeof closes === "number" && closes <= Math.floor(Date.now() / 1000);
}

async function resolveOwn(item: Notification): Promise<OwnResolution> {
  try {
    const got = await call<{ envelope?: string }>("intent.get", {
      intent_id: item.own_intent_id,
    });
    if (!got.envelope) return { kind: "shown", own: null };
    const parsed = parseEnvelope(got.envelope);
    if (parsed === null) return { kind: "shown", own: null };
    const own = { ...parsed, envelope: got.envelope };
    if (isHiddenOwn(item, own)) return { kind: "hidden" };
    return { kind: "shown", own };
  } catch {
    return { kind: "shown", own: null };
  }
}

function openTarget(
  item: Notification,
  own: OwnIntent | null,
  matched: ParsedEnvelope | null,
): ShopTabState | null {
  if (matched?.payload.shop_address && matched.issuer) {
    return {
      ownerDid: matched.issuer,
      shopAddress: matched.payload.shop_address,
      intentId: matched.payload.intent_id,
      envelope: item.matched,
      foundAt: item.source_exchange,
    };
  }
  if (own?.payload.shop_address && (own.issuer || item.own_issuer)) {
    return {
      ownerDid: own.issuer || item.own_issuer,
      shopAddress: own.payload.shop_address,
      intentId: own.payload.intent_id,
      envelope: own.envelope,
    };
  }
  return null;
}

function wantHitFromMatch(item: Notification, matched: ParsedEnvelope | null): MergedHit | null {
  if (matched === null) return null;
  const payload = matched.payload;
  const want = payload.want;
  if (!want) return null;
  const intentId = payload.intent_id || item.key.want_id;
  return {
    intent_id: intentId,
    record_id: item.key.want_id,
    issuer: matched.issuer,
    title: payload.title ?? "",
    summary: payload.summary ?? "",
    lang: payload.lang ?? "en",
    translations: (payload.translations ?? []).map((tr) => ({
      lang: tr.lang,
      title: tr.title ?? "",
      summary: tr.summary ?? null,
    })),
    categories: payload.categories ?? [],
    conversation_address: payload.conversation_address ?? "",
    status: payload.status ?? "active",
    verified: true,
    revocation_status: "",
    age_secs: 0,
    sources: [
      {
        source: item.source_exchange,
        record_id: item.key.want_id,
        received_at_secs: item.received_at_secs,
      },
    ],
    versions_differ: false,
    want: {
      description: want.description ?? { lang: payload.lang ?? "en", text: "" },
      area: want.area,
      window: want.window ?? { earliest_secs: 0, latest_secs: want.closes_at_secs ?? 0 },
      closes_at_secs: want.closes_at_secs ?? 0,
      gives: want.gives ?? [],
      budget: want.budget,
    },
  };
}

function amountLine(matched: ParsedEnvelope | null): HTMLElement | null {
  if (matched === null) return null;
  const budget = matched.payload.want?.budget;
  if (budget) {
    return text(
      "div",
      t("want-hit-budget", { amount: formatMinor(budget.max_minor, budget.currency) }),
      "match-budget",
    );
  }
  const price = offeringPrice(matched.payload);
  if (price !== null) {
    return text(
      "div",
      priceWords(price, matched.payload.product?.unit),
      "match-price",
    );
  }
  return null;
}

function titleLine(
  parsed: ParsedEnvelope | null,
  fallback: string,
  className: string,
): HTMLElement {
  if (parsed === null) return text("div", fallback, className);
  const shown = shownTitle(parsed.payload, currentLanguage());
  const line = text("div", shown.text || fallback, className);
  line.setAttribute("lang", langAttr(shown.lang));
  return line;
}

async function matchCard(
  item: Notification,
  own: OwnIntent | null,
  matched: ParsedEnvelope | null,
  sourceLabels: Map<string, string>,
): Promise<HTMLElement> {
  const card = document.createElement("div");
  card.className = "match-item";
  card.dataset.id = item.id;
  card.dataset.role = item.role;
  card.dataset.ownIntentId = item.own_intent_id;
  card.dataset.seen = String(item.seen);

  const roleWord =
    item.role === "offerer" ? t("matches-role-offerer") : t("matches-role-wanter");
  card.appendChild(text("div", roleWord, "match-role"));
  card.appendChild(
    titleLine(own, item.own_intent_id, "match-own-title"),
  );
  const matchedTitle =
    matched?.payload.title ||
    (item.role === "offerer" ? item.key.want_id : item.key.offering_id);
  card.appendChild(titleLine(matched, matchedTitle, "match-matched-title"));
  const amount = amountLine(matched);
  if (amount) card.appendChild(amount);
  const exchangeLabel =
    sourceLabels.get(item.source_exchange) || shortAddress(item.source_exchange);
  const exchangeEl = text("div", exchangeLine(item, sourceLabels), "match-exchange");
  exchangeEl.title =
    item.caller === "internal" || item.caller === item.source_exchange
      ? item.source_exchange
      : `${item.source_exchange} ${item.caller}`;
  card.appendChild(exchangeEl);

  const actions = document.createElement("div");
  actions.className = "match-actions";
  if (item.role === "offerer") {
    const wantHit = wantHitFromMatch(item, matched);
    if (wantHit) {
      const details = document.createElement("div");
      details.className = "match-want-details";
      appendWantDetails(details, wantHit, exchangeLabel);
      card.appendChild(details);
      appendWantBid(card, wantHit, exchangeLabel, async () => item.matched);
    }
  } else {
    const target = openTarget(item, own, matched);
    const openBtn = text("button", t("matches-open-button"), "button match-open") as HTMLButtonElement;
    if (target === null) {
      openBtn.disabled = true;
    } else {
      openBtn.onclick = () => {
        void openTab("shop", target);
      };
    }
    actions.appendChild(openBtn);
  }

  if (item.seen) {
    actions.appendChild(text("span", t("matches-seen-label"), "match-seen"));
  } else {
    const seenBtn = text(
      "button",
      t("matches-mark-seen-button"),
      "button match-mark-seen",
    ) as HTMLButtonElement;
    seenBtn.onclick = async () => {
      seenBtn.disabled = true;
      try {
        await call("inbox.mark-seen", { ids: [item.id] });
        item.seen = true;
        card.dataset.seen = "true";
        seenBtn.replaceWith(text("span", t("matches-seen-label"), "match-seen"));
        window.dispatchEvent(new Event("roym-matches-changed"));
      } catch (err) {
        seenBtn.disabled = false;
        card.appendChild(
          text("p", t("matches-action-failed", { detail: errText(err) }), "match-action-error"),
        );
      }
    };
    actions.appendChild(seenBtn);
  }

  card.appendChild(actions);
  return card;
}

// A match from a friend exchange is sent by the exchange that was asked, not by
// the one where the offering is published, so both are named. A notification
// from this node has no other sender.
function exchangeLine(item: Notification, sourceLabels: Map<string, string>): string {
  const name = (did: string) => sourceLabels.get(did) || shortAddress(did);
  const exchange = name(item.source_exchange);
  if (item.caller === "internal" || item.caller === item.source_exchange) {
    return t("matches-exchange", { exchange });
  }
  return t("matches-exchange-via", { exchange, sender: name(item.caller) });
}

async function loadSources(): Promise<Map<string, string>> {
  const labels = new Map<string, string>();
  try {
    const res = await call<{ sources?: SourceRow[] }>("exchange.sources");
    for (const row of res.sources ?? []) {
      labels.set(row.did, row.label || row.did);
    }
  } catch {
    // A source list that cannot load falls back to the exchange DID.
  }
  return labels;
}

async function intentTitle(intentId: string): Promise<string> {
  try {
    const got = await call<{ envelope?: string }>("intent.get", { intent_id: intentId });
    if (!got.envelope) return intentId;
    const parsed = parseEnvelope(got.envelope);
    if (parsed === null) return intentId;
    const shown = shownTitle(parsed.payload, currentLanguage());
    return shown.text || intentId;
  } catch {
    return intentId;
  }
}

async function markSeen(ids: string[]): Promise<void> {
  if (ids.length === 0) return;
  for (let i = 0; i < ids.length; i += 100) {
    try {
      await call("inbox.mark-seen", { ids: ids.slice(i, i + 100) });
    } catch {
      return;
    }
  }
  window.dispatchEvent(new Event("roym-matches-changed"));
}

interface Listed {
  item: Notification;
  own: OwnIntent | null;
}

/// Reads the reader's own intent of each notification. Answers the ones to
/// show, and the unseen ones that are hidden.
async function sortByOwn(
  items: Notification[],
  ownCache: Map<string, Promise<OwnResolution>>,
): Promise<{ listed: Listed[]; hidden: string[] }> {
  const listed: Listed[] = [];
  const hidden: string[] = [];
  for (const item of items) {
    let own = ownCache.get(item.own_intent_id);
    if (own === undefined) {
      own = resolveOwn(item);
      ownCache.set(item.own_intent_id, own);
    }
    const resolved = await own;
    if (resolved.kind === "shown") listed.push({ item, own: resolved.own });
    else if (!item.seen) hidden.push(item.id);
  }
  return { listed, hidden };
}

async function appendPage(
  after: string | undefined,
  into: HTMLElement,
  labels: Map<string, string>,
  ownCache: Map<string, Promise<OwnResolution>>,
  state: { shown: number },
): Promise<string | undefined> {
  let cursor = after;
  let repeat = true;
  while (repeat) {
    repeat = false;
    const params: Record<string, unknown> = {};
    if (cursor) params.after = cursor;
    const answer = await call<ListAnswer>("inbox.list", params);
    const { listed, hidden } = await sortByOwn(answer.items ?? [], ownCache);
    // Every question to the node comes before the first card. A card can hold
    // an open view, which is drawn only when its card is on the page.
    await markSeen(hidden);
    for (const { item, own } of listed) {
      const matched = parseEnvelope(item.matched);
      into.appendChild(await matchCard(item, own, matched, labels));
      state.shown += 1;
    }
    cursor = answer.next_after;
    if (listed.length > 0 || !cursor) return cursor;
    repeat = true;
  }
  return cursor;
}

export async function renderMatches(container: HTMLElement): Promise<void> {
  container.replaceChildren();
  const box = document.createElement("div");
  box.className = "matches-screen";
  box.appendChild(text("h2", t("matches-title")));

  const listHost = document.createElement("div");
  listHost.className = "matches-list";
  const mutedHost = document.createElement("div");
  mutedHost.className = "matches-muted";
  box.append(listHost, mutedHost);
  container.appendChild(box);

  let loadedMore = false;
  let heldRefresh = false;
  let pendingRefresh: HTMLButtonElement | null = null;
  let pendingObserver: MutationObserver | null = null;
  const mutedIds = new Set<string>();

  function hasOpenForm(): boolean {
    return listHost.querySelector(".quote-form") !== null;
  }

  function holdsList(): boolean {
    return loadedMore || hasOpenForm();
  }

  function makeMuteButton(card: HTMLElement, intentId: string): HTMLButtonElement {
    const btn = text(
      "button",
      t("matches-mute-button"),
      "button match-mute",
    ) as HTMLButtonElement;
    btn.onclick = async () => {
      btn.disabled = true;
      try {
        await call("inbox.mute", { intent_id: intentId });
        mutedIds.add(intentId);
        applyMutedCards();
        await reloadMuted();
      } catch (err) {
        btn.disabled = false;
        card.appendChild(
          text("p", t("matches-action-failed", { detail: errText(err) }), "match-action-error"),
        );
      }
    };
    return btn;
  }

  function applyMutedCards(): void {
    for (const card of listHost.querySelectorAll<HTMLElement>(".match-item")) {
      const actions = card.querySelector(".match-actions");
      if (!actions) continue;
      const intentId = card.dataset.ownIntentId ?? "";
      const muted = mutedIds.has(intentId);
      const btn = actions.querySelector(".match-mute");
      const label = actions.querySelector(".match-muted");
      if (muted && btn) {
        btn.replaceWith(text("span", t("matches-muted-label"), "match-muted"));
      } else if (!muted && label) {
        label.replaceWith(makeMuteButton(card, intentId));
      } else if (!btn && !label) {
        actions.appendChild(
          muted
            ? text("span", t("matches-muted-label"), "match-muted")
            : makeMuteButton(card, intentId),
        );
      }
    }
  }

  function clearPendingRefresh(): void {
    pendingObserver?.disconnect();
    pendingObserver = null;
    pendingRefresh?.remove();
    pendingRefresh = null;
  }

  function showPendingRefresh(): void {
    if (pendingRefresh !== null && listHost.contains(pendingRefresh)) return;
    const btn = text(
      "button",
      t("matches-new-matches"),
      "button match-new-matches",
    ) as HTMLButtonElement;
    btn.disabled = hasOpenForm();
    btn.onclick = async () => {
      if (hasOpenForm()) return;
      loadedMore = false;
      await reloadList();
    };
    pendingRefresh = btn;
    listHost.prepend(btn);
    pendingObserver = new MutationObserver(() => {
      if (pendingRefresh !== null) pendingRefresh.disabled = hasOpenForm();
    });
    pendingObserver.observe(listHost, { childList: true, subtree: true });
  }

  async function reloadList(): Promise<void> {
    if (holdsList()) {
      heldRefresh = true;
      showPendingRefresh();
      return;
    }
    heldRefresh = false;
    clearPendingRefresh();
    const swapped = await reload();
    if (swapped !== undefined) {
      applyMutedCards();
      if (heldRefresh) await reloadList();
    } else if (holdsList()) {
      showPendingRefresh();
    }
  }

  let sourceLabels: Map<string, string> | null = null;
  async function labels(): Promise<Map<string, string>> {
    if (sourceLabels === null) sourceLabels = await loadSources();
    return sourceLabels;
  }

  const reload = refiller(listHost, async (into) => {
    const loadedLabels = await labels();
    const ownCache = new Map<string, Promise<OwnResolution>>();
    const cardsHost = document.createElement("div");
    cardsHost.className = "match-cards";
    into.appendChild(cardsHost);
    const state = { shown: 0 };
    let next: string | undefined;
    try {
      next = await appendPage(undefined, cardsHost, loadedLabels, ownCache, state);
    } catch (err) {
      into.appendChild(text("p", t("matches-load-failed", { detail: errText(err) }), "matches-error"));
      return true;
    }
    if (state.shown === 0 && !next) {
      into.appendChild(text("p", t("matches-empty"), "matches-empty"));
      return true;
    }
    if (next) {
      const buttonHost = document.createElement("div");
      const moreBtn = text(
        "button",
        t("matches-show-more"),
        "button match-show-more",
      ) as HTMLButtonElement;
      buttonHost.appendChild(moreBtn);
      into.appendChild(buttonHost);
      moreBtn.onclick = async () => {
        moreBtn.disabled = true;
        loadedMore = true;
        const before = state.shown;
        try {
          next = await appendPage(next, cardsHost, loadedLabels, ownCache, state);
          applyMutedCards();
        } catch (err) {
          moreBtn.disabled = false;
          buttonHost.appendChild(
            text("p", t("matches-load-failed", { detail: errText(err) }), "matches-error"),
          );
          return;
        }
        if (state.shown === before && !next) {
          buttonHost.replaceChildren();
          return;
        }
        if (next) {
          moreBtn.disabled = false;
        } else {
          buttonHost.replaceChildren();
        }
      };
    }
    return true;
  }, () => !holdsList());

  const fillMuted = refiller(mutedHost, async (into): Promise<string[] | undefined> => {
    into.appendChild(text("h3", t("matches-muted-heading")));
    let mutes: string[] = [];
    try {
      const res = await call<{ mutes?: string[] }>("inbox.mutes", {});
      mutes = res.mutes ?? [];
    } catch (err) {
      into.appendChild(
        text("p", t("matches-muted-load-failed", { detail: errText(err) }), "matches-muted-error"),
      );
      return;
    }
    if (mutes.length === 0) {
      into.appendChild(text("p", t("matches-muted-empty"), "matches-muted-empty"));
      return mutes;
    }
    for (const intentId of mutes) {
      const row = document.createElement("div");
      row.className = "match-muted-row";
      row.dataset.intentId = intentId;
      row.appendChild(text("span", await intentTitle(intentId), "match-muted-title"));
      const btn = text(
        "button",
        t("matches-unmute-button"),
        "button match-unmute",
      ) as HTMLButtonElement;
      btn.onclick = async () => {
        btn.disabled = true;
        try {
          await call("inbox.unmute", { intent_id: intentId });
          await reloadMuted();
        } catch (err) {
          btn.disabled = false;
          row.appendChild(
            text("p", t("matches-action-failed", { detail: errText(err) }), "match-action-error"),
          );
        }
      };
      row.appendChild(btn);
      into.appendChild(row);
    }
    return mutes;
  });

  async function reloadMuted(): Promise<void> {
    const mutes = await fillMuted();
    if (mutes === undefined) return;
    mutedIds.clear();
    for (const intentId of mutes) mutedIds.add(intentId);
    applyMutedCards();
  }

  async function refresh(): Promise<void> {
    await Promise.all([reloadList(), reloadMuted()]);
  }

  const removeFeed = onFeed((event) => {
    if (!box.isConnected) {
      removeFeed();
      return;
    }
    if (
      "reload" in event ||
      event.kind === "inbox.match" ||
      event.kinds?.includes("inbox.match")
    ) {
      void refresh();
    }
  });

  await refresh();
}
