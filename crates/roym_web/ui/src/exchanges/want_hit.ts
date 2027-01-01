// The want card in search results: the want's own fields and the Bid action.

import { text } from "../dom";
import { formatMinor } from "../money";
import { formatDateTime } from "../i18n/format";
import { t } from "../i18n/i18n";
import { openQuoteForm } from "../quote_form/form";
import { drawWantText } from "../wants/want_text";
import { viewSlot } from "../reputation/view_slot";
import { runEnvelope, type MergedHit } from "./search";

function areaWords(area: Record<string, unknown> | undefined): string {
  if (!area) return "";
  if (area.kind === "named") return String(area.label ?? "");
  if (area.kind === "circle") {
    const lat = Number(area.lat_e6 ?? 0) / 1_000_000;
    const lon = Number(area.lon_e6 ?? 0) / 1_000_000;
    return t("want-hit-circle", {
      lat: lat.toFixed(2),
      lon: lon.toFixed(2),
      radius: String(area.radius_m ?? 0),
    });
  }
  return "";
}

function givesWords(gives: Array<Record<string, unknown>> | undefined): string {
  if (!gives) return "";
  return gives
    .map((entry) => {
      switch (entry.kind) {
        case "currency":
          return t("want-gives-currency");
        case "eep":
          return t("want-gives-eep");
        case "goods-or-service":
          return t("want-gives-goods");
        default:
          return String(entry.kind ?? "");
      }
    })
    .join(", ");
}

export function appendWantDetails(
  card: HTMLElement,
  hit: MergedHit,
  sourceLabel?: string,
): void {
  const want = hit.want;
  drawWantText(card, {
    intent_id: hit.intent_id,
    lang: hit.lang,
    title: hit.title,
    summary: hit.summary,
    translations: hit.translations.map((tr) => ({
      lang: tr.lang,
      title: tr.title ?? "",
      summary: tr.summary ?? "",
    })),
    want: want ? { description: want.description } : undefined,
  });
  if (want) {
    const area = areaWords(want.area as Record<string, unknown> | undefined);
    if (area) card.appendChild(text("p", t("want-hit-area", { area }), "want-hit-area"));
    const windowLine = t("want-hit-window", {
      earliest: formatDateTime(want.window.earliest_secs),
      latest: formatDateTime(want.window.latest_secs),
    });
    card.appendChild(text("p", windowLine, "want-hit-window"));
    card.appendChild(
      text(
        "p",
        t("want-hit-close", { date: formatDateTime(want.closes_at_secs) }),
        "want-hit-close",
      ),
    );
    const gives = givesWords(want.gives as Array<Record<string, unknown>> | undefined);
    if (gives) card.appendChild(text("p", t("want-hit-gives", { gives }), "want-hit-gives"));
    if (want.budget) {
      card.appendChild(
        text(
          "p",
          t("want-hit-budget", {
            amount: formatMinor(want.budget.max_minor, want.budget.currency),
          }),
          "want-hit-budget",
        ),
      );
    }
  }
  const source = hit.sources[0]?.source ?? "";
  card.appendChild(
    text(
      "p",
      t("want-hit-source", { source: sourceLabel || source }),
      "want-hit-source",
    ),
  );
  card.appendChild(text("p", t("want-hit-issuer", { issuer: hit.issuer }), "want-hit-issuer"));
}

export function appendWantBid(
  card: HTMLElement,
  hit: MergedHit,
  sourceLabel: string | undefined,
  loadEnvelope: () => Promise<string | null>,
): void {
  const source = hit.sources[0]?.source ?? "";
  const place = `want:${hit.intent_id}`;
  card.appendChild(viewSlot({ subject: hit.issuer, place, foundAt: source || undefined }));
  const bidHost = document.createElement("div");
  bidHost.className = "want-hit-bid-form";
  const bidBtn = text("button", t("want-hit-bid"), "button want-hit-bid") as HTMLButtonElement;
  bidBtn.onclick = async () => {
    bidBtn.disabled = true;
    try {
      const envelope = await loadEnvelope();
      if (!envelope) {
        card.appendChild(text("p", t("exchanges-engage-gone"), "want-hit-gone"));
        return;
      }
      await openQuoteForm(
        bidHost,
        { issuer: hit.issuer, card_type: "quote", direction: "incoming" },
        "",
        async () => {},
        undefined,
        undefined,
        hit.issuer,
        {
          envelope,
          homeExchange: source,
          homeExchangeName: sourceLabel,
          wantTitle: hit.title,
          conversationAddress: hit.conversation_address,
        },
      );
    } finally {
      bidBtn.disabled = false;
    }
  };
  card.append(bidBtn, bidHost);
}

export function renderWantHit(
  hit: MergedHit,
  runId: string,
  sourceLabel?: string,
): HTMLElement {
  const card = document.createElement("div");
  card.className = "search-hit want-hit";
  card.dataset.intentId = hit.intent_id;
  card.dataset.verified = String(hit.verified);
  appendWantDetails(card, hit, sourceLabel);
  appendWantBid(card, hit, sourceLabel, () => runEnvelope(runId, hit.record_id));
  return card;
}
