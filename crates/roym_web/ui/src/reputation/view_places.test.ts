// Where the view of a person opens, and which exchanges it reads from each
// place. An exchange that the other party named is never read.

import { afterEach, describe, expect, it, vi } from "vitest";
import { type AgreementView, renderAgreementPanelView } from "../deals/agreement_panel";
import { renderWantHit } from "../exchanges/want_hit";
import type { MergedHit } from "../exchanges/search";
import { loadReputationTexts } from "../i18n/i18n";
import { renderAsListedTap } from "../screens/as_listed_tap";
import { renderContacts } from "../screens/contacts";
import { type CardRow, messageElement } from "../screens/messages";
import { computeNewestQuoteMap } from "../screens/thread_enquiry";
import { refiller } from "../dom";
import { renderOfferingPage } from "../shop/offering_page";
import { envelopeFor, offerPayload } from "../testing/shop";
import { type Handler, stubRpc } from "../testing/stub-rpc";
import { renderWantBids } from "../wants/bids";
import { viewSlot } from "./view_slot";

const me = vi.hoisted(() => ({ did: "did:key:zReader" }));
vi.mock("../session/login", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  whoami: () => Promise.resolve({ person_did: me.did, auth: "delegated" }),
}));

await loadReputationTexts();

const OWN = "did:key:zOwnExchange";
const NAMED = "did:key:zExchangeThatWasNamed";
const totals = { records: 0, withdrawn: 0, with_not_received: 0 };

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

/// Each test looks up its own person, so that nothing is kept from another.
const person = (name: string) => `did:key:z${name}Person000000000000`;

function node(extra: Record<string, Handler> = {}) {
  return stubRpc({
    "exchange.sources": () => ({ sources: [{ did: OWN }] }),
    "exchange.read-evidence": () => ({ records: [], totals, opinions: [] }),
    "exchange.probe-info": () => ({ name: "Guild", issuer_did: "did:key:zOwner" }),
    "transaction.shown-records": () => ({ deals: [] }),
    "transaction.asked-contacts": () => ({ questions: [] }),
    "contacts.list": () => [],
    ...extra,
  });
}

/// The exchanges that the view read, after the person pressed its button.
async function exchangesRead(
  host: HTMLElement,
  calls: ReturnType<typeof stubRpc>,
  expected: number,
): Promise<unknown[]> {
  document.body.appendChild(host);
  const button = await vi.waitFor(() => {
    const found = host.querySelector<HTMLButtonElement>(".view-open");
    expect(found).not.toBeNull();
    return found!;
  });
  button.click();
  const reads = () => calls.filter((c) => c.method === "exchange.read-evidence");
  await vi.waitFor(() => expect(reads()).toHaveLength(expected));
  await new Promise((r) => setTimeout(r, 10));
  return reads().map((c) => c.params.exchange);
}

function card(type: string, id: string, issuer: string, data: Record<string, unknown>): CardRow {
  return {
    message_id: `msg_${id}`,
    conversation: "conv_1",
    direction: "incoming",
    sender_timestamp_ms: 1,
    card_type: type,
    version: 1,
    known: true,
    verified: true,
    expired: false,
    record_id: id,
    issuer,
    data,
    stored_at_secs: 1,
  };
}

/// One card of a chat, the last one by default, drawn as the thread draws it.
function drawn(cards: CardRow[], at = cards.length - 1): HTMLElement {
  const last = cards[at];
  const message = {
    id: last.message_id,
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
    me.did,
    async () => {},
  );
}

describe("where the view opens in a chat", () => {
  it("reads the exchange of the reader's own enquiry first, under a quote", async () => {
    const calls = node();
    const writer = person("Quote");
    const enquiry = card("enquiry", "rec_enquiry", me.did, { found_at: NAMED });
    const quote = card("quote", "rec_quote", writer, {
      quote_id: "quo_1",
      counterparty_did: me.did,
      quote_author_did: writer,
      answers: { kind: "enquiry", record_id: "rec_enquiry" },
      terms: { commitments: [] },
    });

    expect(await exchangesRead(drawn([enquiry, quote]), calls, 2)).toEqual([NAMED, OWN]);
  });

  it("does not read the exchange that an enquiry names", async () => {
    const calls = node();
    const enquiry = card("enquiry", "rec_in", person("Enquiry"), { found_at: NAMED });

    expect(await exchangesRead(drawn([enquiry]), calls, 1)).toEqual([OWN]);
  });

  it.each(["shown-deal", "standing-card"])("reads the reader's own under a %s card", async (type) => {
    const calls = node();
    const shown = card(type, `rec_${type}`, person(type), { kind: "deal" });

    const host = drawn([shown]);
    expect(await exchangesRead(host, calls, 1)).toEqual([OWN]);
    expect(host.querySelector(".shown-sender-unchecked")).not.toBeNull();
  });
});

describe("who signed a shown card, against the rest of the chat", () => {
  const warning = ".shown-sender-another";

  it.each(["enquiry", "quote"])("warns when a later %s has another signer", async (type) => {
    const calls = node();
    const signer = person(`Early${type}`);
    const shown = card("standing-card", `rec_early_${type}`, signer, { kind: "standing" });
    const later = card(type, `rec_late_${type}`, person(`Sender${type}`), {});

    const host = drawn([shown, later], 0);
    expect(host.querySelector(`.shown-signer ${warning}`)).not.toBeNull();
    await exchangesRead(host, calls, 1);

    expect(host.querySelector(`.view-panel ${warning}`)).not.toBeNull();
    expect(host.querySelector(".shown-sender-unchecked")).toBeNull();
  });

  it.each([
    ["the same signer", {}],
    ["a quote of the reader", { issuer: me.did, direction: "outgoing" as const }],
    ["a quote that was not checked", { issuer: person("Forged"), verified: false }],
  ])("does not warn for %s", (_case, change) => {
    node();
    const signer = person("Same");
    const shown = card("standing-card", "rec_same", signer, { kind: "standing" });
    const quote = { ...card("quote", "rec_q", signer, {}), ...change };

    const host = drawn([shown, quote], 0);

    expect(host.querySelector(warning)).toBeNull();
    expect(host.querySelector(".shown-sender-unchecked")).not.toBeNull();
  });
});

describe("where the view opens away from a chat", () => {
  it("does not read the home exchange that a bid names", async () => {
    const bid = {
      conversation: "conv_1",
      bidder_did: person("Bid"),
      quote_id: "quo_1",
      quote_record_id: "rec_bid",
      sequence: 1,
      version_count: 1,
      state: "open",
      gives: [],
      receives: [],
      totals: { currency: "EUR", gives_minor: 1, receives_minor: 1 },
      quote_expires_at_secs: 4_000_000_000,
      home_exchange: NAMED,
      notices: [],
    };
    const calls = node({
      "transaction.bids": () => ({
        intent_id: "int_w",
        latest_record_id: "rec_w",
        bids: [bid],
        truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderWantBids(host, "int_w");

    expect(await exchangesRead(host, calls, 1)).toEqual([OWN]);
  });

  it("reads where an as-listed offering was found first", async () => {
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
        cancellation_terms: { lang: "en", text: "Free" },
        refund_terms: { lang: "en", text: "Full" },
        dispute_path: { lang: "en", text: "Write" },
        quote_valid_secs: 3600,
        payment_timing: "after-work",
      },
    };
    const calls = node({
      "intent.verify": () => ({ verified: true, issuer: person("Listed"), payload: offering }),
    });
    const host = document.createElement("div");
    renderAsListedTap(
      host,
      { loadEnvelope: async () => "{}", conversationAddress: "did:key:zOwnerConv", foundAt: NAMED },
      async () => {},
    );

    expect(await exchangesRead(host, calls, 2)).toEqual([NAMED, OWN]);
  });

  it("reads where the reader opened an offering page first", async () => {
    const owner = person("Offering");
    const calls = node({
      "intent.verify": () => ({
        verified: true,
        issuer: owner,
        payload: offerPayload(),
        can_agree_as_listed: false,
      }),
    });
    const host = document.createElement("div");
    const state = {
      ownerDid: owner,
      shopAddress: "did:key:zShop",
      intentId: "int_kurta",
      envelope: envelopeFor(offerPayload()),
      foundAt: NAMED,
    };
    await renderOfferingPage(host, state, () => {});

    expect(await exchangesRead(host, calls, 2)).toEqual([NAMED, OWN]);
  });

  it("reads the reader's own for a contact", async () => {
    const did = person("Contact");
    const calls = node({
      "contacts.list": () => [{ person_did: did, display_name: "Alice" }],
      "profile.get": () => null,
    });
    const host = document.createElement("div");
    await renderContacts(host);
    host.querySelector<HTMLButtonElement>(".contacts-profile-button")!.click();

    expect(await exchangesRead(host, calls, 1)).toEqual([OWN]);
  });

  it("reads the source that a want in the results names first", async () => {
    const calls = node();
    const hit: MergedHit = {
      intent_id: "int_w",
      record_id: "rec_w",
      issuer: person("Want"),
      issued_at_secs: 1,
      title: "Rice",
      summary: "Rice",
      lang: "en",
      categories: [],
      conversation_address: "did:key:zWanter",
      sources: [{ source: NAMED }] as MergedHit["sources"],
      variants: [],
      translations: [],
    } as unknown as MergedHit;
    const host = document.createElement("div");
    host.appendChild(renderWantHit(hit, "run_1", "Bob's exchange"));

    expect(await exchangesRead(host, calls, 2)).toEqual([NAMED, OWN]);
  });

  it("reads the reader's own in the panel of a formed deal", async () => {
    const calls = node();
    const view: AgreementView = {
      quote_record_id: "rec_agr",
      quote_id: "quo_1",
      conversation: "conv_1",
      quote_author_did: me.did,
      counterparty_did: person("Deal"),
      state: "agreed",
      pair: { state: "complete" },
      terms: { currency: "EUR", home_exchange: NAMED, commitments: [] },
      commitments: [],
    } as unknown as AgreementView;
    const host = renderAgreementPanelView(view, me.did, async () => {}, async () => {});

    expect(await exchangesRead(host, calls, 1)).toEqual([OWN]);
  });
});

describe("a view and the page it is on", () => {
  const press = (slot: HTMLElement) => slot.querySelector<HTMLButtonElement>(".view-open")!.click();
  const settle = () => new Promise((r) => setTimeout(r, 30));

  it("asks no exchange when the person leaves while the view loads", async () => {
    const calls = node();
    await import("./view_panel");
    const slot = viewSlot({ subject: person("Left"), place: "contact" });
    document.body.appendChild(slot);
    press(slot);
    slot.remove();
    await settle();

    expect(calls.filter((c) => c.method === "exchange.read-evidence")).toEqual([]);
    expect(slot.querySelector(".view-panel")).toBeNull();
  });

  it("is open again in content that a redraw puts on the page", async () => {
    node();
    const target = { subject: person("Redrawn"), place: "contact" };
    const host = document.createElement("div");
    document.body.appendChild(host);
    // The new content reaches the page some steps after the view is built.
    const draw = refiller(host, async (into) => {
      into.appendChild(viewSlot(target));
      for (let step = 0; step < 100; step++) await Promise.resolve();
    });
    await draw();
    press(host);
    await vi.waitFor(() => expect(host.querySelector(".view-panel")).not.toBeNull());

    await draw();

    await vi.waitFor(() => expect(host.querySelector(".view-panel")).not.toBeNull());
  });
});
