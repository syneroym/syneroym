import { describe, expect, it } from "vitest";
import type { CardRow } from "./messages";
import { computeNewestAgreementCardMap, isSkippedRepeatCard } from "./thread_enquiry";

function makeCard(overrides: Partial<CardRow> & { message_id: string; sender_timestamp_ms: number }): CardRow {
  return {
    conversation: "conv1",
    direction: "incoming",
    card_type: "agreement-progress",
    version: 1,
    known: true,
    verified: true,
    expired: false,
    record_id: "rec_p1",
    data: { agreement: "rec_agr_1" },
    stored_at_secs: 1,
    ...overrides,
  };
}

describe("computeNewestAgreementCardMap", () => {
  it("ignores repeat cards when a non-repeat card for the agreement is drawn", () => {
    const first = makeCard({
      message_id: "m_receipt_1",
      sender_timestamp_ms: 1000,
      card_type: "agreement-receipt",
      record_id: "rec_r1",
      data: { quote_record_id: "rec_agr_1" },
    });
    const progress = makeCard({
      message_id: "m_prog_1",
      sender_timestamp_ms: 2000,
    });
    const duplicateProgress = makeCard({
      message_id: "m_prog_dup",
      sender_timestamp_ms: 3000,
      repeat: true,
    });

    const map = computeNewestAgreementCardMap([first, progress, duplicateProgress]);
    expect(map.get("rec_agr_1")).toBe("m_prog_1");
    expect(isSkippedRepeatCard(duplicateProgress, map)).toBe(true);
  });

  it("falls back to the newest repeat card when every card for an agreement is a repeat", () => {
    const duplicateReceipt = makeCard({
      message_id: "m_receipt_dup",
      sender_timestamp_ms: 1000,
      card_type: "agreement-receipt",
      record_id: "rec_r1",
      data: { quote_record_id: "rec_agr_1" },
      repeat: true,
    });
    const duplicateProgress = makeCard({
      message_id: "m_prog_dup",
      sender_timestamp_ms: 2000,
      repeat: true,
    });

    const map = computeNewestAgreementCardMap([duplicateReceipt, duplicateProgress]);
    expect(map.get("rec_agr_1")).toBe("m_prog_dup");
    expect(isSkippedRepeatCard(duplicateReceipt, map)).toBe(true);
    expect(isSkippedRepeatCard(duplicateProgress, map)).toBe(false);
  });

  it("only picks among messages present in the loaded conversation.history page", () => {
    const first = makeCard({
      message_id: "m_receipt_1",
      sender_timestamp_ms: 1000,
      card_type: "agreement-receipt",
      record_id: "rec_r1",
      data: { quote_record_id: "rec_agr_1" },
    });
    const unpagedProgress = makeCard({
      message_id: "m_prog_outside_page",
      sender_timestamp_ms: 2000,
    });

    const loaded = new Set(["m_receipt_1"]);
    const map = computeNewestAgreementCardMap([first, unpagedProgress], loaded);
    expect(map.get("rec_agr_1")).toBe("m_receipt_1");
  });

  it("falls back to a loaded repeat card when the non-repeat card is outside the loaded page", () => {
    const olderNonRepeat = makeCard({
      message_id: "m_receipt_old",
      sender_timestamp_ms: 1000,
      repeat: false,
    });
    const loadedRepeat = makeCard({
      message_id: "m_prog_repeat_in_page",
      sender_timestamp_ms: 2000,
      repeat: true,
    });

    const loaded = new Set(["m_prog_repeat_in_page"]);
    const map = computeNewestAgreementCardMap([olderNonRepeat, loadedRepeat], loaded);
    expect(map.get("rec_agr_1")).toBe("m_prog_repeat_in_page");
    expect(isSkippedRepeatCard(loadedRepeat, map)).toBe(false);
  });

  it("compares (sender_timestamp_ms, message_id) explicitly instead of relying on array order", () => {
    const newer = makeCard({
      message_id: "m_prog_2",
      sender_timestamp_ms: 2000,
    });
    const older = makeCard({
      message_id: "m_prog_1",
      sender_timestamp_ms: 1000,
    });
    expect(computeNewestAgreementCardMap([newer, older]).get("rec_agr_1")).toBe("m_prog_2");

    const tieB = makeCard({
      message_id: "m_tie_b",
      sender_timestamp_ms: 2000,
    });
    const tieA = makeCard({
      message_id: "m_tie_a",
      sender_timestamp_ms: 2000,
    });
    expect(computeNewestAgreementCardMap([tieB, tieA]).get("rec_agr_1")).toBe("m_tie_b");
  });
});
