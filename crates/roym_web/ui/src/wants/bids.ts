// The bids on one want: side-by-side columns on wide screens, cards on
// narrow screens, with totals, notices and the four actions.

import { errText, text } from "../dom";
import { renderDealTotalsBlock } from "../deals/deal_totals";
import { t } from "../i18n/i18n";
import { formatMinor } from "../money";
import { openTab } from "../navigation";
import { homeNoticeSlot } from "../reputation/home_notice_slot";
import { viewSlot } from "../reputation/view_slot";
import { call } from "../rpc";

interface BidTotals {
  currency: string;
  gives_minor?: number;
  receives_minor?: number;
}

interface BidView {
  conversation: string;
  bidder_did: string;
  quote_id: string;
  quote_record_id: string;
  sequence: number;
  version_count: number;
  state: string;
  decline_code?: string;
  gives: unknown[];
  receives: unknown[];
  totals: BidTotals;
  difference_minor?: number;
  quote_expires_at_secs: number;
  home_exchange?: string;
  notices: string[];
}

interface BidsOutput {
  intent_id: string;
  latest_record_id: string;
  bids: BidView[];
  truncated: boolean;
}

export function bidNoticeWord(code: string): string {
  switch (code) {
    case "kind-not-in-gives":
      return t("want-bid-notice-kind");
    case "answers-earlier-version":
      return t("want-bid-notice-earlier");
    case "category-differs":
      return t("want-bid-notice-category");
    case "home-exchange-not-published":
      return t("want-bid-notice-home");
    case "totals-overflow":
      return t("want-bid-notice-overflow");
    default:
      return code;
  }
}

export function bidStateWord(state: string): string {
  switch (state) {
    case "open":
      return t("want-bid-state-open");
    case "accepting":
      return t("want-bid-state-accepting");
    case "accepted":
      return t("want-bid-state-accepted");
    case "declined":
      return t("want-bid-state-declined");
    case "expired":
      return t("want-bid-state-expired");
    case "not-formed":
      return t("want-bid-state-not-formed");
    default:
      return state;
  }
}

export async function renderWantBids(
  host: HTMLElement,
  intentId: string,
  onChanged?: () => Promise<void>,
): Promise<void> {
  host.replaceChildren();
  const wrap = document.createElement("div");
  wrap.className = "want-bids";
  wrap.appendChild(text("h3", t("want-bids-heading")));
  host.appendChild(wrap);
  let out: BidsOutput;
  try {
    await call("transaction.drive", {}).catch(() => undefined);
    out = await call<BidsOutput>("transaction.bids", { intent_id: intentId });
  } catch (err) {
    wrap.appendChild(text("p", t("want-bids-load-failed", { detail: errText(err) }), "want-bids-error"));
    return;
  }
  if (out.truncated) {
    wrap.appendChild(text("p", t("want-bids-truncated"), "want-bids-truncated"));
  }
  if (out.bids.length === 0) {
    wrap.appendChild(text("p", t("want-bids-empty"), "want-bids-empty"));
    return;
  }
  const redraw = async () => {
    await onChanged?.();
    await renderWantBids(host, intentId, onChanged);
  };
  const grid = document.createElement("div");
  grid.className = "want-bid-grid";
  for (const bid of out.bids) {
    grid.appendChild(bidCard(bid, redraw));
  }
  wrap.appendChild(grid);
}

function bidCard(bid: BidView, onChanged?: () => Promise<void>): HTMLElement {
  const card = document.createElement("div");
  card.className = "want-bid";
  card.dataset.quoteId = bid.quote_id;
  card.dataset.state = bid.state;

  card.appendChild(text("p", t("want-bid-bidder", { bidder: bid.bidder_did }), "want-bid-bidder"));
  card.appendChild(
    text("p", t("want-bid-version", { n: String(bid.version_count) }), "want-bid-version"),
  );
  card.appendChild(text("p", bidStateWord(bid.state), "want-bid-state"));

  const currency = bid.totals?.currency ?? "";
  const give = BigInt(bid.totals?.gives_minor ?? 0);
  const receive = BigInt(bid.totals?.receives_minor ?? 0);
  const difference =
    bid.difference_minor !== undefined ? BigInt(bid.difference_minor) : receive - give;
  card.appendChild(renderDealTotalsBlock({ give, receive, difference }, currency));
  if (bid.totals?.gives_minor !== undefined && bid.totals?.receives_minor !== undefined) {
    const gives = text("p", "", "want-bid-gives");
    const receives = text("p", "", "want-bid-receives");
    gives.textContent = t("want-bid-totals", {
      gives: formatMinor(bid.totals.gives_minor, currency),
      receives: formatMinor(bid.totals.receives_minor, currency),
    });
    receives.remove();
    card.appendChild(gives);
  }

  const notices = document.createElement("ul");
  notices.className = "want-bid-notices";
  for (const notice of bid.notices ?? []) {
    notices.appendChild(text("li", bidNoticeWord(notice), "want-bid-notice"));
  }
  if ((bid.notices ?? []).length > 0) card.appendChild(notices);
  if (bid.state === "open") {
    card.append(
      homeNoticeSlot({ homeExchange: bid.home_exchange, otherDid: bid.bidder_did }),
      // The bidder chose the home exchange, so the view does not read it.
      viewSlot({ subject: bid.bidder_did, place: `bid:${bid.quote_id}` }),
    );
  }

  if (bid.decline_code) {
    card.appendChild(
      text("p", t("want-bid-decline-code", { code: bid.decline_code }), "want-bid-decline-code"),
    );
  }

  const actions = document.createElement("div");
  actions.className = "want-bid-actions";
  if (bid.state === "open") {
    const accept = text("button", t("want-bid-accept"), "button want-bid-accept") as HTMLButtonElement;
    accept.onclick = async () => {
      accept.disabled = true;
      try {
        await call("agreement.accept", { quote_record_id: bid.quote_record_id });
        await onChanged?.();
      } catch (err) {
        card.appendChild(text("p", errText(err), "want-bid-error"));
        accept.disabled = false;
      }
    };
    actions.appendChild(accept);

    const decline = text("button", t("want-bid-decline"), "button want-bid-decline") as HTMLButtonElement;
    decline.onclick = async () => {
      decline.disabled = true;
      try {
        await call("deal.decline", { declines: bid.quote_record_id });
        await onChanged?.();
      } catch (err) {
        card.appendChild(text("p", errText(err), "want-bid-error"));
        decline.disabled = false;
      }
    };
    actions.appendChild(decline);

    const suggest = text(
      "button",
      t("want-bid-suggest"),
      "button want-bid-suggest",
    ) as HTMLButtonElement;
    suggest.onclick = () => {
      void openTab("messages", {
        conversationId: bid.conversation,
        preFill: { description: t("want-bid-suggest-prefix") },
      });
    };
    actions.appendChild(suggest);
  }
  if (bid.state !== "declined" && bid.state !== "expired") {
    const chat = text("button", t("want-bid-open-chat"), "button want-bid-open-chat") as HTMLButtonElement;
    chat.onclick = () => {
      void openTab("messages", { conversationId: bid.conversation });
    };
    actions.appendChild(chat);
  }
  card.appendChild(actions);
  return card;
}
