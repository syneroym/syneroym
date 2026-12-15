import { afterEach, describe, expect, it, vi } from "vitest";
import { eepLimitNotice } from "./eep_limit";
import type { CardRow } from "../screens/messages";
import { stubRpc } from "../testing/stub-rpc";

afterEach(() => {
  vi.unstubAllGlobals();
});

const AUTHOR = "did:key:zAuthor";
const COUNTERPARTY = "did:key:zCounterparty";

function quoteCard(commitments: Array<Record<string, unknown>>, extra: Record<string, unknown> = {}): CardRow {
  return {
    message_id: "m1",
    conversation: "conv1",
    direction: "incoming",
    sender_timestamp_ms: 1_700_000_000_000,
    stored_at_secs: 1_700_000_000,
    card_type: "quote",
    version: 1,
    known: true,
    verified: true,
    expired: false,
    issuer: AUTHOR,
    record_id: "rec_q",
    data: {
      quote_id: "q1",
      counterparty_did: COUNTERPARTY,
      terms: { currency: "INR", commitments },
      ...extra,
    },
  };
}

describe("eepLimitNotice", () => {
  it("returns null when there is no eep-issue to this party", () => {
    const card = quoteCard([{ kind: "fulfilment", giver: "quote-author" }]);
    expect(eepLimitNotice(card, COUNTERPARTY)).toBeNull();

    const authorGivesIssue = quoteCard([
      { kind: "eep-issue", giver: "quote-author", eep: { face_value_minor: 10000 } },
    ]);
    expect(eepLimitNotice(authorGivesIssue, AUTHOR)).toBeNull();
  });

  it("shows within and over notices for author and counterparty and updates on Set a limit", async () => {
    let limitMinor: number | undefined;
    const calls = stubRpc({
      "limit.check": (params) => {
        const projected = 10000 + Number(params.add_minor);
        const over = limitMinor !== undefined && projected > limitMinor;
        return { held_minor: 10000, projected_minor: projected, limit_minor: limitMinor, over };
      },
      "limit.set": (params) => {
        limitMinor = params.max_minor === null ? undefined : Number(params.max_minor);
        return {};
      },
    });

    // Counterparty receives an EEP issued by author -> within limit first, then over after setting a lower limit.
    const forCp = quoteCard([
      { kind: "eep-issue", giver: "quote-author", eep: { face_value_minor: 20000 } },
    ]);
    const cpEl = eepLimitNotice(forCp, COUNTERPARTY)!;
    expect(cpEl).not.toBeNull();
    await vi.waitFor(() => {
      expect(cpEl.querySelector(".quote-limit-projected")?.textContent).toContain("300.00");
    });
    expect(cpEl.querySelector(".quote-limit-over")).toBeNull();

    cpEl.querySelector<HTMLButtonElement>(".quote-limit-set-button")!.click();
    cpEl.querySelector<HTMLInputElement>(".quote-limit-input")!.value = "250";
    cpEl.querySelector<HTMLButtonElement>(".quote-limit-save-button")!.click();
    await vi.waitFor(() => {
      expect(cpEl.querySelector(".quote-limit-over")?.textContent).toContain("250.00");
    });
    expect(calls.some((c) => c.method === "limit.set" && c.params.max_minor === 25000)).toBe(true);

    // Author receives an EEP issued by counterparty.
    const forAuthor = quoteCard([
      { kind: "eep-issue", giver: "counterparty", eep: { face_value_minor: 15000 } },
    ]);
    const authorEl = eepLimitNotice(forAuthor, AUTHOR)!;
    await vi.waitFor(() => {
      expect(authorEl.querySelector(".quote-limit-projected")?.textContent).toContain("250.00");
    });
  });

  it("passes returning items and avoids a false over notice, and hides on failing check", async () => {
    const calls = stubRpc({
      "limit.check": () => ({ held_minor: 20000, projected_minor: 10000, limit_minor: 15000, over: false }),
    });
    const card = quoteCard([
      { kind: "eep-issue", giver: "quote-author", eep: { face_value_minor: 10000 } },
      { kind: "eep-return", giver: "counterparty", eep: { eep_id: "eep_ret", version: 2 } },
    ]);
    const el = eepLimitNotice(card, COUNTERPARTY)!;
    await vi.waitFor(() => {
      expect(el.querySelector(".quote-limit-projected")?.textContent).toContain("100.00");
    });
    expect(el.querySelector(".quote-limit-over")).toBeNull();
    const chk = calls.find((c) => c.method === "limit.check")!;
    expect(chk.params.returning).toEqual([{ eep_id: "eep_ret", version: 2 }]);

    stubRpc({
      "limit.check": () => {
        throw new Error("offline");
      },
    });
    const broken = eepLimitNotice(card, COUNTERPARTY)!;
    await vi.waitFor(() => expect(broken.children.length).toBe(0));

    // Also respects an explicit `quote_author_did` when present.
    const explicitCalls = stubRpc({
      "limit.check": () => ({ held_minor: 0, projected_minor: 10000, over: false }),
    });
    const explicit = quoteCard(
      [{ kind: "eep-issue", giver: "quote-author", eep: { face_value_minor: 10000 } }],
      { quote_author_did: "did:key:zExplicitAuthor" },
    );
    const explicitEl = eepLimitNotice(explicit, COUNTERPARTY)!;
    await vi.waitFor(() => {
      expect(explicitEl.querySelector(".quote-limit-projected")?.textContent).toContain("100.00");
    });
    expect(explicitCalls[0].params.issuer_did).toBe("did:key:zExplicitAuthor");
  });
});
