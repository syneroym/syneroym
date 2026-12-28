// A quote names both people of a deal, so the thread offers no way to forward
// one. A forwarded quote that arrives from another Hub is still shown.

import { afterEach, describe, expect, it, vi } from "vitest";
import { RECORD_FORWARD_CONTENT_TYPE } from "../chat/record_forward";
import { t } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { type CardRow, messageElement } from "./messages";

const ME = "did:key:zMe";

afterEach(() => vi.unstubAllGlobals());

function draw(
  message: Partial<Parameters<typeof messageElement>[0]>,
  cards: CardRow[] = [],
): HTMLElement {
  return messageElement(
    { id: "msg_1", direction: "incoming", state: "delivered", ...message } as Parameters<
      typeof messageElement
    >[0],
    new Map(cards.map((card) => [card.message_id, card])),
    cards,
    new Map(),
    new Map(),
    "conv_1",
    ME,
    async () => {},
  );
}

describe("forwarding in a thread", () => {
  it("offers no Forward button on a quote card", () => {
    const quote: CardRow = {
      message_id: "msg_1",
      conversation: "conv_1",
      direction: "incoming",
      sender_timestamp_ms: 1,
      card_type: "quote",
      version: 1,
      known: true,
      verified: true,
      expired: false,
      record_id: "rec_q",
      data: { quote_id: "quo_1", counterparty_did: ME, terms: { commitments: [] } },
      stored_at_secs: 1,
    };
    const drawn = draw({ content_type: "application/vnd.roym.card+json" }, [quote]);
    expect(drawn.querySelector(".record-forward-button")).toBeNull();
  });

  it("still shows a quote that another Hub forwarded", async () => {
    stubRpc({
      "quote.verify": () => ({
        verified: true,
        issuer: "did:key:zAuthor",
        payload: { counterparty_did: ME, terms: { currency: "INR", commitments: [] } },
      }),
    });
    const drawn = draw({
      content_type: RECORD_FORWARD_CONTENT_TYPE,
      body: JSON.stringify({ record_forward_version: 1, record_type: "quote", envelope: "E" }),
    });
    expect(drawn.querySelector(".record-forward-heading")?.textContent).toBe(
      t("record-forward-quote-heading"),
    );
    await vi.waitFor(() =>
      expect(drawn.querySelector(".record-forward-quote-hidden")).not.toBeNull(),
    );
  });
});
