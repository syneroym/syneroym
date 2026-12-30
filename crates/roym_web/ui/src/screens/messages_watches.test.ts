import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { renderMessages } from "./messages";

const ME = "did:key:zMyOwnPersonDid000000000";
const PEER = "did:key:zTheOtherPartyDid0000000";
const AGREEMENT = "rec_agr_1";

afterEach(() => vi.unstubAllGlobals());

const CARD = {
  message_id: "m_1",
  conversation: "conv_1",
  direction: "incoming",
  sender_timestamp_ms: 1000,
  card_type: "agreement-receipt",
  version: 1,
  known: true,
  verified: true,
  expired: false,
  record_id: "rec_receipt_1",
  data: { quote_record_id: AGREEMENT },
  stored_at_secs: 1,
};

const MESSAGE = {
  id: "m_1",
  conversation: "conv_1",
  author: "peer-1",
  direction: "incoming",
  sender_timestamp_ms: 1000,
  content_type: "application/vnd.roym.card+json",
  body_encoding: "utf8",
  body: "{}",
  state: "delivered",
};

describe("a thread with a deal that the other party wrote about", () => {
  it("says so on the closed deal, from this node's own watch", async () => {
    const calls = stubRpc({
      "conversation.list": () => ({
        conversations: [{ id: "conv_1", peer_address: "peer-1", message_count: 1 }],
      }),
      "transaction.sync": () => ({}),
      "transaction.thread": () => ({ cards: [CARD] }),
      "conversation.history": () => ({ messages: [MESSAGE] }),
      "agreement.get": () => ({
        quote_record_id: AGREEMENT,
        quote_id: "quo_1",
        conversation: "conv_1",
        quote_author_did: PEER,
        counterparty_did: ME,
        state: "agreed",
        pair: { state: "complete" },
        terms: { currency: "INR", home_exchange: "did:key:zHome", commitments: [] },
        commitments: [],
      }),
      "exchange.deal-watches": () => ({
        watches: [
          {
            agreement: AGREEMENT,
            home_exchange: "did:key:zHome",
            standing: { state: "sealed", other_wrote: true },
          },
        ],
      }),
    });
    const host = document.createElement("div");
    await renderMessages(host, ME);
    await vi.waitFor(() =>
      expect(host.querySelector(".opinion-closed-note")?.textContent).toBe(
        t("opinion-closed-note"),
      ),
    );
    const asked = calls.filter((c) => c.method === "exchange.deal-watches");
    expect(asked.map((c) => c.params)).toEqual([{ agreements: [AGREEMENT] }]);
  });
});
