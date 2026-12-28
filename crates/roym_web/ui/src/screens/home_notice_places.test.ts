import { afterEach, describe, expect, it, vi } from "vitest";
import { shortAddress } from "../groups/words";
import { t } from "../i18n/i18n";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import { renderWantBids } from "../wants/bids";
import { renderAsListedTap } from "./as_listed_tap";
import { type CardRow, messageElement } from "./messages";
import { computeNewestQuoteMap } from "./thread_enquiry";

const ME = "did:key:zMyOwnPersonDid000000000";
const WRITER = "did:key:zTheQuoteAuthorDid000000";
const OWNER = "did:key:zExchangeOwnerDid0000000";
const HOME = "did:key:zHomeExchangeOfTheDeal00";
const FOUND = "did:key:zExchangeWhereItWasFound";

afterEach(() => vi.unstubAllGlobals());

function stub(issuer: string = OWNER, extra: Record<string, Handler> = {}) {
  return stubRpc({
    "exchange.sources": () => ({ sources: [] }),
    "exchange.probe-info": () => ({ name: "Guild", issuer_did: issuer }),
    ...extra,
  });
}

const published = (exchange: string) =>
  t("home-notice-where", {
    name: `Guild (${shortAddress(exchange)})`,
    owner: shortAddress(OWNER),
  });

function card(type: string, recordId: string, data: Record<string, unknown>): CardRow {
  return {
    message_id: `msg_${recordId}`,
    conversation: "conv_1",
    direction: "incoming",
    sender_timestamp_ms: 1,
    card_type: type,
    version: 1,
    known: true,
    verified: true,
    expired: false,
    record_id: recordId,
    issuer: WRITER,
    data,
    stored_at_secs: 1,
  };
}

/// A quote card addressed to me, with the enquiry card it answers when there
/// is one, drawn as the thread draws it.
function drawQuote(
  answers: Record<string, unknown>,
  enquiry?: CardRow,
): HTMLElement {
  const quote = card("quote", "rec_quote", {
    quote_id: "quo_1",
    counterparty_did: ME,
    quote_author_did: WRITER,
    answers,
    terms: { home_exchange: HOME, commitments: [] },
  });
  const cards = enquiry ? [enquiry, quote] : [quote];
  const message = {
    id: quote.message_id,
    direction: "incoming",
    state: "delivered",
    content_type: "application/vnd.roym.card+json",
    body: "",
  } as unknown as Parameters<typeof messageElement>[0];
  return messageElement(
    message,
    new Map(cards.map((c) => [c.message_id, c])),
    cards,
    new Map(),
    computeNewestQuoteMap(cards),
    "conv_1",
    ME,
    async () => {},
  );
}

const noticeText = (host: HTMLElement) =>
  [...host.querySelectorAll(".home-notice > *")].map((line) => line.textContent);

const checking = [HOME, FOUND].map((exchange) =>
  t("home-notice-checking", { name: shortAddress(exchange) }),
);

/// The lines of the notice once the exchange has answered.
async function drawn(host: HTMLElement): Promise<string[]> {
  await vi.waitFor(() => {
    const lines = noticeText(host) as string[];
    expect(lines.length).toBeGreaterThan(0);
    expect(lines.filter((line) => checking.includes(line))).toEqual([]);
  });
  return noticeText(host) as string[];
}

describe("the notice on a quote card", () => {
  it("compares with the exchange named in the enquiry that the quote answers", async () => {
    stub();
    const enquiry = card("enquiry", "rec_enquiry", { found_at: FOUND });
    const host = drawQuote({ kind: "enquiry", record_id: "rec_enquiry" }, enquiry);
    expect(await drawn(host)).toEqual([published(HOME), t("home-notice-elsewhere")]);
  });

  it.each([
    ["a want", { kind: "want", intent_id: "int_w", record_id: "rec_want" }],
    ["a demand", { kind: "demand", record_id: "rec_demand" }],
  ])("is shown for a quote that answers %s", async (_name, answers) => {
    stub();
    expect(await drawn(drawQuote(answers))).toEqual([published(HOME)]);
  });

  it("lets the person accept before the exchange has answered", async () => {
    const calls = stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.probe-info": () => new Promise(() => {}),
      "agreement.accept": () => ({}),
    });
    const host = drawQuote({ kind: "demand", record_id: "rec_demand" });
    const accept = host.querySelector<HTMLButtonElement>(".accept-quote-button")!;
    expect(accept.disabled).toBe(false);
    accept.click();
    await vi.waitFor(() => expect(calls.some((c) => c.method === "agreement.accept")).toBe(true));
  });
});

describe("the notice on a bid", () => {
  const bid = (state: string) => ({
    conversation: "conv_1",
    bidder_did: OWNER,
    quote_id: "quo_1",
    quote_record_id: `rec_${state}`,
    sequence: 1,
    version_count: 1,
    state,
    gives: [],
    receives: [],
    totals: { currency: "EUR", gives_minor: 1, receives_minor: 1 },
    quote_expires_at_secs: 4_000_000_000,
    home_exchange: HOME,
    notices: [],
  });

  it("stands on a bid that can be accepted, and warns about its owner", async () => {
    stub(OWNER, {
      "transaction.bids": () => ({
        intent_id: "int_w",
        latest_record_id: "rec_w",
        bids: [bid("open"), bid("not-formed")],
        truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderWantBids(host, "int_w");
    const open = host.querySelector<HTMLElement>('.want-bid[data-state="open"]')!;
    expect(await drawn(open)).toEqual([published(HOME), t("home-notice-other-runs")]);
    expect(host.querySelector('.want-bid[data-state="not-formed"] .home-notice')).toBeNull();
  });
});

describe("the notice in the as-listed panel", () => {
  const offering = {
    intent_id: "int_1",
    kind: "offer",
    title: "Hedge trimming",
    lang: "en",
    categories: ["gardening"],
    conversation_address: "did:key:zOwnerConv",
    acceptance: "confirm-first",
    price: { currency: "EUR", model: "fixed", amount_minor: 3500 },
    accepts: [{ kind: "currency", methods: ["cash"], payee: "A. Gardener" }],
    deal_terms: {
      cancellation_terms: { lang: "en", text: "Free until 24 hours before" },
      refund_terms: { lang: "en", text: "Full refund" },
      dispute_path: { lang: "en", text: "Write to us first" },
      quote_valid_secs: 3600,
      payment_timing: "after-work",
    },
  };

  async function tap(foundAt?: string): Promise<HTMLElement> {
    const host = document.createElement("div");
    renderAsListedTap(
      host,
      { loadEnvelope: async () => "{}", conversationAddress: "did:key:zOwnerConv", foundAt },
      async () => {},
    );
    await vi.waitFor(() => expect(host.querySelector("button.as-listed-send")).not.toBeNull());
    return host;
  }

  const verified: Record<string, Handler> = {
    "intent.verify": () => ({ verified: true, issuer: WRITER, payload: offering }),
  };

  it("names the exchange where the offering was found, and warns about its owner", async () => {
    stub(WRITER, verified);
    const lines = await drawn(await tap(FOUND));
    expect(lines).toEqual([
      t("home-notice-where", {
        name: `Guild (${shortAddress(FOUND)})`,
        owner: shortAddress(WRITER),
      }),
      t("home-notice-other-runs"),
    ]);
  });

  it("says that nothing can be published without such an exchange", async () => {
    stub(OWNER, verified);
    expect(await drawn(await tap())).toEqual([t("home-notice-none")]);
  });
});
