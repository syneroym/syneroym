// Bid-mode quote submission: resolving the want envelope a revision answers,
// setting home_exchange and opening the conversation with the wanter.

import { text } from "../dom";
import { t } from "../i18n/i18n";
import { openTab } from "../navigation";
import { findListings, runEnvelope } from "../exchanges/search";
import { call } from "../rpc";

export interface QuoteBidInput {
  envelope: string;
  homeExchange: string;
  wantTitle: string;
  homeExchangeName?: string;
  conversationAddress?: string;
}

interface BidCard {
  record_id?: string;
  card_type?: string;
  data?: Record<string, unknown>;
}

export async function findWantEnvelope(intentId: string): Promise<string | null> {
  const found = await findListings({
    kind: "want",
    intent_ids: [intentId],
    page: { size: 1 },
  });
  const hit = found.hits.find((entry) => entry.intent_id === intentId && entry.kind === "want");
  if (!hit) return null;
  return runEnvelope(found.runId, hit.record_id);
}

export function bidBanner(bid: QuoteBidInput): HTMLElement {
  return text(
    "p",
    t("quote-bid-on", {
      want: bid.wantTitle,
      exchange: bid.homeExchangeName || bid.homeExchange,
    }),
    "quote-bid-on",
  );
}

export async function submitWantQuote(
  reqCard: BidCard,
  bid: QuoteBidInput | undefined,
  quoteId: string | undefined,
  expiresInSecs: number,
  terms: Record<string, unknown>,
): Promise<boolean> {
  let wantEnvelope: string | undefined = bid?.envelope;
  let wantIntentId: string | undefined;
  let wantHomeExchange: string | undefined = bid?.homeExchange;
  if (reqCard.card_type === "quote") {
    const data = reqCard.data;
    const answers = data?.answers as
      | { kind?: string; record_id?: string; intent_id?: string }
      | undefined;
    if (answers?.kind === "want") {
      wantIntentId = answers.intent_id;
      const priorHome = (data?.terms as { home_exchange?: string } | undefined)?.home_exchange;
      if (!wantHomeExchange && priorHome) wantHomeExchange = priorHome;
    }
  }
  if (!wantEnvelope && wantIntentId) {
    wantEnvelope = (await findWantEnvelope(wantIntentId)) ?? undefined;
  }
  if (wantIntentId && !wantEnvelope) return false;
  if (wantHomeExchange) {
    terms.home_exchange = wantHomeExchange;
  }
  await call("quote.set", {
    want: { envelope: wantEnvelope },
    ...(quoteId ? { quote_id: quoteId } : {}),
    expires_in_secs: expiresInSecs,
    terms,
  });
  if (bid?.conversationAddress) {
    const opened = await call<{ conversation_id: string }>("conversation.open", {
      address: bid.conversationAddress,
    });
    await openTab("messages", { conversationId: opened.conversation_id });
  }
  return true;
}
