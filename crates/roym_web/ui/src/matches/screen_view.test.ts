// An open view of a person stays open when the Matches screen is drawn again.

import { afterEach, describe, expect, it, vi } from "vitest";
import { loadReputationTexts } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { renderMatches } from "./screen";

vi.mock("../session/login", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  whoami: () => Promise.resolve({ person_did: "did:key:zReader", auth: "delegated" }),
}));

await loadReputationTexts();

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

/// An answer that takes a moment, as one from a node does.
const later = <T>(value: T) => new Promise<T>((done) => setTimeout(() => done(value), 5));

/// A want of another person that matched one of the reader's offerings.
function match(n: number) {
  return {
    id: `notif_${n}`,
    key: { want_id: `int_want_${n}`, offering_id: `int_own_${n}` },
    role: "offerer",
    own_intent_id: `int_own_${n}`,
    own_issuer: "did:key:zReader",
    matched: JSON.stringify({
      issuer: `did:key:zBuyerNumber${n}000000000000`,
      payload: {
        intent_id: `int_want_${n}`,
        kind: "want",
        title: `Need ${n}`,
        summary: "",
        lang: "en",
        categories: [],
        conversation_address: "did:key:zConv",
        status: "active",
        want: { closes_at_secs: Math.floor(Date.now() / 1000) + 3_600 },
      },
    }),
    source_exchange: "did:key:zExchange",
    caller: "internal",
    received_at_secs: 1,
    seen: true,
  };
}

describe("an open view on the Matches screen", () => {
  it("is still open after the screen is drawn again", async () => {
    stubRpc({
      // The third match is hidden and unseen, so the screen marks it seen.
      "inbox.list": () => later({ items: [match(1), match(2), { ...match(3), seen: false }] }),
      "inbox.mark-seen": () => later({}),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": ({ intent_id }) =>
        later(
          intent_id === "int_own_3"
            ? { envelope: JSON.stringify({ payload: { status: "withdrawn" } }) }
            : {},
        ),
      "exchange.sources": () => ({ sources: [] }),
      "transaction.shown-records": () => ({ deals: [] }),
      "transaction.asked-contacts": () => ({ questions: [] }),
      "contacts.list": () => [],
    });
    const host = document.createElement("div");
    document.body.appendChild(host);
    const openButton = () => host.querySelector<HTMLButtonElement>(".match-item .view-open");
    const panel = () => host.querySelector(".match-item .view-panel");
    await renderMatches(host);
    await vi.waitFor(() => expect(openButton()).not.toBeNull());
    openButton()!.click();
    await vi.waitFor(() => expect(panel()).not.toBeNull());

    await renderMatches(host);

    await vi.waitFor(() => expect(panel()).not.toBeNull());
  });
});
