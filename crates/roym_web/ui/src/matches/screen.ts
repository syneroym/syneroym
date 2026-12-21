// The Matches tab: notifications from the node's inbox, grouped by the
// person's own intent, and the mutes that turn them off.

import { errText, refiller, text } from "../dom";
import { currentLanguage, t } from "../i18n/i18n";
import { langAttr } from "../i18n/text_lang";
import { formatMinor } from "../money";
import { type ShopTabState, openTab } from "../navigation";
import { shownTitle } from "../screens/tap_terms";
import { call } from "../rpc";
import { offeringPrice, readPayload, type Payload } from "../shop/payload";
import { priceWords } from "../shop/price";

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

interface EnvelopePayload extends Payload {
  shop_address?: string;
  want?: {
    closes_at_secs?: number;
    budget?: { currency: string; max_minor: number };
  } | null;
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

async function resolveOwn(item: Notification): Promise<OwnIntent | null> {
  try {
    const got = await call<{ envelope?: string }>("intent.get", {
      intent_id: item.own_intent_id,
    });
    if (!got.envelope) return null;
    const parsed = parseEnvelope(got.envelope);
    if (parsed === null || isHiddenOwn(item, { ...parsed, envelope: got.envelope })) {
      return null;
    }
    return { ...parsed, envelope: got.envelope };
  } catch {
    return null;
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
  reload: () => Promise<void>,
  refresh: () => Promise<void>,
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
  const exchangeLabel = sourceLabels.get(item.source_exchange) || item.source_exchange;
  card.appendChild(
    text("div", t("matches-exchange", { exchange: exchangeLabel }), "match-exchange"),
  );

  const actions = document.createElement("div");
  actions.className = "match-actions";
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
        window.dispatchEvent(new Event("roym-matches-changed"));
        await reload();
      } catch (err) {
        seenBtn.disabled = false;
        card.appendChild(
          text("p", t("matches-action-failed", { detail: errText(err) }), "match-action-error"),
        );
      }
    };
    actions.appendChild(seenBtn);
  }

  const muteBtn = text(
    "button",
    t("matches-mute-button"),
    "button match-mute",
  ) as HTMLButtonElement;
  muteBtn.onclick = async () => {
    muteBtn.disabled = true;
    try {
      await call("inbox.mute", { intent_id: item.own_intent_id });
      await refresh();
    } catch (err) {
      muteBtn.disabled = false;
      card.appendChild(
        text("p", t("matches-action-failed", { detail: errText(err) }), "match-action-error"),
      );
    }
  };
  actions.appendChild(muteBtn);
  card.appendChild(actions);
  return card;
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

  const reload = refiller(listHost, async (into) => {
    let items: Notification[] = [];
    try {
      const answer = await call<ListAnswer>("inbox.list", {});
      items = answer.items ?? [];
    } catch (err) {
      into.appendChild(text("p", t("matches-load-failed", { detail: errText(err) }), "matches-error"));
      return;
    }
    const labels = await loadSources();
    const ownCache = new Map<string, Promise<OwnIntent | null>>();
    let shown = 0;
    for (const item of items) {
      let own = ownCache.get(item.own_intent_id);
      if (own === undefined) {
        own = resolveOwn(item);
        ownCache.set(item.own_intent_id, own);
      }
      const resolvedOwn = await own;
      if (resolvedOwn === null) continue;
      const matched = parseEnvelope(item.matched);
      const card = await matchCard(item, resolvedOwn, matched, labels, reload, refresh);
      into.appendChild(card);
      shown += 1;
    }
    if (shown === 0) {
      into.appendChild(text("p", t("matches-empty"), "matches-empty"));
    }
  });

  async function reloadMuted(): Promise<void> {
    mutedHost.replaceChildren();
    mutedHost.appendChild(text("h3", t("matches-muted-heading")));
    let mutes: string[] = [];
    try {
      const res = await call<{ mutes?: string[] }>("inbox.mutes", {});
      mutes = res.mutes ?? [];
    } catch (err) {
      mutedHost.appendChild(
        text("p", t("matches-muted-load-failed", { detail: errText(err) }), "matches-muted-error"),
      );
      return;
    }
    if (mutes.length === 0) {
      mutedHost.appendChild(text("p", t("matches-muted-empty"), "matches-muted-empty"));
      return;
    }
    for (const intentId of mutes) {
      const row = document.createElement("div");
      row.className = "match-muted-row";
      row.dataset.intentId = intentId;
      row.appendChild(text("span", intentId, "match-muted-id"));
      const btn = text(
        "button",
        t("matches-unmute-button"),
        "button match-unmute",
      ) as HTMLButtonElement;
      btn.onclick = async () => {
        btn.disabled = true;
        try {
          await call("inbox.unmute", { intent_id: intentId });
          await refresh();
        } catch (err) {
          btn.disabled = false;
          row.appendChild(
            text("p", t("matches-action-failed", { detail: errText(err) }), "match-action-error"),
          );
        }
      };
      row.appendChild(btn);
      mutedHost.appendChild(row);
    }
  }

  async function refresh(): Promise<void> {
    await Promise.all([reload(), reloadMuted()]);
  }

  await refresh();
}
