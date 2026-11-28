import { afterEach, describe, expect, it, vi } from "vitest";
import { stubRpc } from "../testing/stub-rpc";
import { type CardRow, renderCardActions } from "./messages";

const ME = "did:key:me";

afterEach(() => {
  vi.unstubAllGlobals();
});

function enquiryCard(): CardRow {
  return {
    message_id: "m_enq",
    conversation: "conv-1",
    direction: "incoming",
    sender_timestamp_ms: 1000,
    card_type: "enquiry",
    version: 1,
    known: true,
    verified: true,
    expired: false,
    record_id: "rec_enq",
    data: { listing_id: "lst_1", as_listed: { record_id: "rec_listing" } },
    stored_at_secs: 1,
  } as unknown as CardRow;
}

/// The owner's reason line, one sentence per reason the node can give.
describe("the owner's as-listed reason line", () => {
  const cases: Array<[reason: string, expected: string]> = [
    ["confirm-first", "This offering waits for you to confirm each request."],
    ["answer-in-progress", "This answer is being signed. The owner should try again in a moment."],
    ["cap-reached", "This offering is waiting for you: it reached its limit of 3 open instant agreements."],
    ["counterparty-holds-one", "This person already has an open instant agreement for this offering."],
    ["signing-not-ready", "Signing is not ready on this device, so this offering waits."],
    ["slot-check-failed", "The slot service did not answer, so this offering waits."],
  ];

  it("shows each of the six reasons in English", async () => {
    let reason = cases[0][0];
    stubRpc({
      "deal.as-listed-status": () => ({
        instant_cap: 3,
        waiting: [{ enquiry_record_id: "rec_enq", reason }],
      }),
    });

    for (const [code, expected] of cases) {
      reason = code;
      const host = document.createElement("div");
      renderCardActions(host, enquiryCard(), "conv-1", ME, async () => {});
      await vi.waitFor(() => {
        const line = host.querySelector(".as-listed-waiting");
        expect(line?.textContent).toBe(expected);
      });
      host.remove();
    }
  });
});

describe("the counterparty waits", () => {
  it("shows the waiting line for a quote the node accepted", () => {
    const quote = {
      message_id: "m_quote",
      conversation: "conv-1",
      direction: "incoming",
      sender_timestamp_ms: 1000,
      card_type: "quote",
      version: 1,
      known: true,
      verified: true,
      expired: false,
      deal_state: "accepted",
      record_id: "rec_q1",
      data: { quote_id: "q1", counterparty_did: ME, terms: { quote_expires_at_secs: 20000 } },
      stored_at_secs: 1,
    } as unknown as CardRow;

    const host = document.createElement("div");
    renderCardActions(host, quote, "conv-1", ME, async () => {});
    const notice = host.querySelector(".quote-waiting-notice");
    expect(notice).not.toBeNull();
    expect(notice?.textContent).toBe("Waiting for the other side to confirm...");
  });
});
