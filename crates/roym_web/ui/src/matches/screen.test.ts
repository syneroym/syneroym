import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { _resetForTest, startFeed } from "../events";
import { activate } from "../i18n/i18n";
import { setTabOpener } from "../navigation";
import { stubRpc } from "../testing/stub-rpc";
import { renderMatches } from "./screen";

const NOW = Math.floor(Date.now() / 1000);

function offerEnvelope(title: string, amountMinor: number): string {
  return JSON.stringify({
    issuer: "did:key:zSeller",
    payload: {
      intent_id: "int_offer_1",
      kind: "offer",
      slug: "kurta",
      title,
      summary: "Handloom cotton.",
      lang: "en",
      translations: [],
      categories: ["clothing"],
      conversation_address: "did:key:zConv",
      shop_address: "did:key:zShop",
      status: "active",
      price: { currency: "INR", model: "fixed", amount_minor: amountMinor, tax_included: true },
      accepts: [],
      images: [],
      attributes: [],
      variants: [],
      links: [],
    },
  });
}

function wantEnvelope(
  intentId: string,
  title: string,
  closesAt: number,
  status = "active",
): string {
  return JSON.stringify({
    issuer: "did:key:zMe",
    payload: {
      intent_id: intentId,
      kind: "want",
      slug: intentId,
      title,
      summary: "",
      lang: "en",
      categories: ["clothing"],
      conversation_address: "did:key:zConv",
      status,
      want: {
        closes_at_secs: closesAt,
        budget: { currency: "INR", max_minor: 50_000 },
      },
    },
  });
}

function offeringEnvelope(intentId: string, title: string): string {
  return JSON.stringify({
    issuer: "did:key:zMe",
    payload: {
      intent_id: intentId,
      kind: "offer",
      slug: intentId,
      title,
      summary: "",
      lang: "en",
      categories: ["clothing"],
      conversation_address: "did:key:zConv",
      shop_address: "did:key:zOwnShop",
      status: "active",
      price: { currency: "INR", model: "fixed", amount_minor: 60_000, tax_included: true },
      accepts: [],
      images: [],
      attributes: [],
      variants: [],
      links: [],
    },
  });
}

function notification(overrides: Record<string, unknown>): Record<string, unknown> {
  return {
    id: "notif_1",
    key: {
      want_id: "int_want_1",
      offering_id: "int_offer_1",
      offering_record_id: "rec_offer_1",
    },
    role: "wanter",
    own_intent_id: "int_want_1",
    own_issuer: "did:key:zMe",
    matched: offerEnvelope("Cotton kurta", 60_000),
    source_exchange: "did:key:zEx",
    caller: "did:key:zEx",
    received_at_secs: NOW,
    valid_until_secs: NOW + 3_600,
    seen: false,
    ...overrides,
  };
}

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  _resetForTest();
  setTabOpener(null);
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the Matches screen", () => {
  it("lists wanter and offerer matches with titles, price or budget, and the exchange label", async () => {
    const first = notification({});
    const second = notification({
      id: "notif_2",
      role: "offerer",
      own_intent_id: "int_own_offer",
      own_issuer: "did:key:zMe",
      matched: JSON.stringify({
        issuer: "did:key:zBuyer",
        payload: {
          intent_id: "int_buyer_want",
          kind: "want",
          slug: "need-kurta",
          title: "Need kurta",
          summary: "",
          lang: "en",
          categories: ["clothing"],
          conversation_address: "did:key:zConv",
          status: "active",
          want: {
            closes_at_secs: NOW + 3_600,
            budget: { currency: "INR", max_minor: 50_000 },
          },
        },
      }),
      key: {
        want_id: "int_buyer_want",
        offering_id: "int_own_offer",
        offering_record_id: "rec_own_offer",
      },
      seen: true,
    });
    const own: Record<string, string> = {
      int_want_1: wantEnvelope("int_want_1", "Kurta for me", NOW + 3_600),
      int_own_offer: offeringEnvelope("int_own_offer", "My kurta"),
    };
    const calls = stubRpc({
      "inbox.list": () => ({ items: [first, second], unseen: 1 }),
      "exchange.sources": () => ({
        sources: [{ did: "did:key:zEx", label: "Crafted Guild" }],
      }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": (params) => ({ envelope: own[String(params.intent_id)] }),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(2));
    const cards = [...host.querySelectorAll<HTMLElement>(".match-item")];
    expect(cards.map((card) => card.dataset.id)).toEqual(["notif_1", "notif_2"]);
    expect(cards[0].querySelector(".match-role")?.textContent).toBe("For your want");
    expect(cards[0].querySelector(".match-own-title")?.textContent).toBe("Kurta for me");
    expect(cards[0].querySelector(".match-matched-title")?.textContent).toBe("Cotton kurta");
    expect(cards[0].querySelector(".match-price")?.textContent).toContain("600");
    expect(cards[0].querySelector(".match-exchange")?.textContent).toContain("Crafted Guild");
    expect(cards[1].querySelector(".match-role")?.textContent).toBe("For your offering");
    expect(cards[1].querySelector(".match-own-title")?.textContent).toBe("My kurta");
    expect(cards[1].querySelector(".match-matched-title")?.textContent).toBe("Need kurta");
    expect(cards[1].querySelector(".match-budget")?.textContent).toContain("500");
    expect(cards[1].querySelector(".match-seen")).not.toBeNull();
    expect(cards[1].querySelector(".match-mark-seen")).toBeNull();

    const opener = vi.fn().mockResolvedValue(undefined);
    setTabOpener(opener);
    cards[0].querySelector<HTMLButtonElement>(".match-open")!.click();
    expect(opener).toHaveBeenCalledWith("shop", {
      ownerDid: "did:key:zSeller",
      shopAddress: "did:key:zShop",
      intentId: "int_offer_1",
      envelope: first.matched,
      foundAt: first.source_exchange,
    });
    expect(calls.some((call) => call.method === "exchange.sources")).toBe(true);
  });

  it("hides a match whose own want is withdrawn or past its close time", async () => {
    const items = [
      notification({
        id: "active",
        own_intent_id: "int_active",
        key: { want_id: "int_active", offering_id: "int_offer_1", offering_record_id: "rec_1" },
      }),
      notification({
        id: "closed",
        own_intent_id: "int_closed",
        key: { want_id: "int_closed", offering_id: "int_offer_1", offering_record_id: "rec_1" },
      }),
      notification({
        id: "withdrawn",
        own_intent_id: "int_withdrawn",
        key: { want_id: "int_withdrawn", offering_id: "int_offer_1", offering_record_id: "rec_1" },
      }),
    ];
    const own: Record<string, string> = {
      int_active: wantEnvelope("int_active", "Still open", NOW + 3_600),
      int_closed: wantEnvelope("int_closed", "Past close", NOW - 10),
      int_withdrawn: wantEnvelope("int_withdrawn", "Withdrawn", NOW + 3_600, "withdrawn"),
    };
    const marked: string[] = [];
    stubRpc({
      "inbox.list": () => ({ items, unseen: 3 }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": (params) => ({ envelope: own[String(params.intent_id)] }),
      "inbox.mark-seen": (params) => {
        marked.push(...(params.ids as string[]));
        return {};
      },
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(1));
    expect(host.querySelector<HTMLElement>(".match-item")?.dataset.id).toBe("active");
    expect(marked.sort()).toEqual(["closed", "withdrawn"]);
  });

  it("marks a match seen and reloads the list", async () => {
    const item = notification({});
    let seen = false;
    const calls = stubRpc({
      "inbox.list": () => ({
        items: [{ ...item, seen }],
        unseen: seen ? 0 : 1,
      }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": () => ({
        envelope: wantEnvelope("int_want_1", "Kurta for me", NOW + 3_600),
      }),
      "inbox.mark-seen": (params) => {
        expect(params.ids).toEqual(["notif_1"]);
        seen = true;
        return {};
      },
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-mark-seen")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".match-mark-seen")!.click();
    await vi.waitFor(() => expect(host.querySelector(".match-seen")).not.toBeNull());
    expect(host.querySelector<HTMLElement>(".match-item")?.dataset.seen).toBe("true");
    expect(calls.some((call) => call.method === "inbox.mark-seen")).toBe(true);
  });

  it("mutes a match and unmutes it from the Muted section", async () => {
    const item = notification({});
    const mutes: string[] = [];
    const calls = stubRpc({
      "inbox.list": () => ({ items: [item], unseen: 1 }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [...mutes] }),
      "intent.get": () => ({
        envelope: wantEnvelope("int_want_1", "Kurta for me", NOW + 3_600),
      }),
      "inbox.mute": (params) => {
        mutes.push(String(params.intent_id));
        return {};
      },
      "inbox.unmute": (params) => {
        const index = mutes.indexOf(String(params.intent_id));
        if (index >= 0) mutes.splice(index, 1);
        return {};
      },
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-mute")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".match-mute")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".match-muted-title")?.textContent).toBe("Kurta for me"),
    );
    expect(calls.find((call) => call.method === "inbox.mute")?.params).toEqual({
      intent_id: "int_want_1",
    });
    host.querySelector<HTMLButtonElement>(".match-unmute")!.click();
    await vi.waitFor(() => expect(host.querySelector(".match-muted-row")).toBeNull());
    expect(calls.find((call) => call.method === "inbox.unmute")?.params).toEqual({
      intent_id: "int_want_1",
    });
  });

  it("shows an empty list when no matches are stored", async () => {
    stubRpc({
      "inbox.list": () => ({ items: [], unseen: 0 }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".matches-empty")).not.toBeNull());
    expect(host.querySelector(".match-item")).toBeNull();
  });

  it("shows a match with its intent id when intent.get fails", async () => {
    const item = notification({});
    stubRpc({
      "inbox.list": () => ({ items: [item], unseen: 1 }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": () => new Error("storage down"),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-item")).not.toBeNull());
    expect(host.querySelector(".match-own-title")?.textContent).toBe("int_want_1");
  });

  it("names both exchanges when the match was sent by another one", async () => {
    stubRpc({
      "inbox.list": () => ({
        items: [notification({ source_exchange: "did:key:zFar", caller: "did:key:zNear" })],
        unseen: 1,
      }),
      "exchange.sources": () => ({
        sources: [{ did: "did:key:zNear", label: "Near Exchange" }],
      }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": () => new Error("storage down"),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-exchange")).not.toBeNull());
    const line = host.querySelector(".match-exchange")?.textContent;
    expect(line).toBe("Found at did:key:zFar, sent by Near Exchange");
  });

  it("abbreviates unknown exchanges and senders on a match card", async () => {
    const far = "did:key:h7wy1f7qpqh89eo5km8ugxk4rptd9m4h5mnqo6zt1mb59ooj4t9hx4sy";
    const near = "did:key:h7wy36tabek9ik75co38yrxwzh5zry8r1tpih7t7sqzbc74brtckeaea";
    stubRpc({
      "inbox.list": () => ({
        items: [notification({ source_exchange: far, caller: near })],
        unseen: 1,
      }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": () => new Error("storage down"),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-exchange")).not.toBeNull());
    const lineEl = host.querySelector(".match-exchange");
    const line = lineEl?.textContent;
    expect(line).toBe("Found at did:key:h…4t9hx4sy, sent by did:key:h…rtckeaea");
    expect(line).not.toContain(far);
    expect(line).not.toContain(near);
    expect(lineEl?.getAttribute("title")).toContain(far);
    expect(lineEl?.getAttribute("title")).toContain(near);
  });

  it("reads later pages when the first page is hidden and shows more on request", async () => {
    const hidden = notification({
      id: "hidden",
      own_intent_id: "int_withdrawn",
      key: { want_id: "int_withdrawn", offering_id: "int_offer_1", offering_record_id: "rec_1" },
    });
    const visible = notification({
      id: "visible",
      own_intent_id: "int_active",
      key: { want_id: "int_active", offering_id: "int_offer_1", offering_record_id: "rec_1" },
    });
    const older = notification({
      id: "older",
      own_intent_id: "int_active",
      key: { want_id: "int_active", offering_id: "int_offer_2", offering_record_id: "rec_2" },
    });
    const own: Record<string, string> = {
      int_withdrawn: wantEnvelope("int_withdrawn", "Withdrawn", NOW + 3_600, "withdrawn"),
      int_active: wantEnvelope("int_active", "Still open", NOW + 3_600),
    };
    stubRpc({
      "inbox.list": (params) => {
        if (params.after === "cursor_1") {
          return { items: [older], unseen: 3, next_after: "cursor_2" };
        }
        if (params.after === "cursor_2") return { items: [visible], unseen: 3 };
        return { items: [hidden], unseen: 3, next_after: "cursor_1" };
      },
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": (params) => ({ envelope: own[String(params.intent_id)] }),
      "inbox.mark-seen": () => ({}),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(1));
    expect(host.querySelector<HTMLElement>(".match-item")?.dataset.id).toBe("older");
    const more = host.querySelector<HTMLButtonElement>(".match-show-more");
    expect(more).not.toBeNull();
    more!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(2));
    expect(host.querySelector(".match-show-more")).toBeNull();
  });

  it("shows the want card and a Bid button on an offerer match", async () => {
    const want = JSON.stringify({
      issuer: "did:key:zBuyer",
      payload: {
        intent_id: "int_buyer_want",
        kind: "want",
        slug: "need-kurta",
        title: "Need kurta",
        summary: "",
        lang: "en",
        categories: ["clothing"],
        conversation_address: "did:key:zConv",
        status: "active",
        want: {
          description: { lang: "en", text: "Need a kurta" },
          area: { kind: "named", label: "Near the market" },
          window: { earliest_secs: NOW, latest_secs: NOW + 3_600 },
          closes_at_secs: NOW + 3_600,
          gives: [{ kind: "currency", methods: ["cash"] }],
          budget: { currency: "INR", max_minor: 50_000 },
        },
      },
    });
    const item = notification({
      id: "offerer_match",
      role: "offerer",
      own_intent_id: "int_own_offer",
      matched: want,
      key: {
        want_id: "int_buyer_want",
        offering_id: "int_own_offer",
        offering_record_id: "rec_own_offer",
      },
    });
    stubRpc({
      "inbox.list": () => ({ items: [item], unseen: 1 }),
      "exchange.sources": () => ({
        sources: [{ did: "did:key:zEx", label: "Crafted Guild" }],
      }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": () => ({
        envelope: offeringEnvelope("int_own_offer", "My kurta"),
      }),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-item")).not.toBeNull());
    expect(host.querySelector(".match-open")).toBeNull();
    expect(host.querySelector(".want-hit-area")?.textContent).toContain("Near the market");
    const bid = host.querySelector<HTMLButtonElement>(".want-hit-bid");
    expect(bid).not.toBeNull();
    bid!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    expect(host.querySelector(".quote-bid-on")?.textContent).toContain("Crafted Guild");
  });

  it("shows a muted intent's title and falls back to its id", async () => {
    stubRpc({
      "inbox.list": () => ({ items: [], unseen: 0 }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: ["int_named", "int_unknown"] }),
      "intent.get": (params) =>
        params.intent_id === "int_named"
          ? { envelope: wantEnvelope("int_named", "Named want", NOW + 3_600) }
          : new Error("missing"),
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelectorAll(".match-muted-row")).toHaveLength(2));
    const rows = [...host.querySelectorAll<HTMLElement>(".match-muted-row")];
    expect(rows[0].querySelector(".match-muted-title")?.textContent).toBe("Named want");
    expect(rows[1].querySelector(".match-muted-title")?.textContent).toBe("int_unknown");
  });

  it("refreshes on an inbox.match feed event while shown and stops once removed", async () => {
    class FakeEventSource {
      static instances: FakeEventSource[] = [];
      readyState = 1;
      listeners = new Map<string, Set<(e: MessageEvent) => void>>();
      onerror: ((e: Event) => void) | null = null;
      constructor(public url: string) {
        FakeEventSource.instances.push(this);
      }
      addEventListener(type: string, fn: (e: MessageEvent) => void): void {
        if (!this.listeners.has(type)) this.listeners.set(type, new Set());
        this.listeners.get(type)?.add(fn);
      }
      removeEventListener(type: string, fn: (e: MessageEvent) => void): void {
        this.listeners.get(type)?.delete(fn);
      }
      emit(type: string, data: string): void {
        const event = { data, lastEventId: "" } as MessageEvent;
        for (const fn of this.listeners.get(type) || []) fn(event);
      }
      close(): void {
        this.readyState = 2;
      }
    }
    vi.stubGlobal("EventSource", FakeEventSource);
    const calls = stubRpc({
      "inbox.list": () => ({ items: [], unseen: 0 }),
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [] }),
    });
    startFeed();
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderMatches(host);
    const initial = calls.filter((c) => c.method === "inbox.list").length;
    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n2" }),
    );
    await new Promise((resolve) => setTimeout(resolve, 220));
    await vi.waitFor(() =>
      expect(calls.filter((c) => c.method === "inbox.list").length).toBeGreaterThan(initial),
    );
    const afterRefresh = calls.filter((c) => c.method === "inbox.list").length;
    host.remove();
    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n3" }),
    );
    await new Promise((resolve) => setTimeout(resolve, 220));
    expect(calls.filter((c) => c.method === "inbox.list").length).toBe(afterRefresh);
  });

  it("keeps an open bid form and its typed value across ready and inbox.match events", async () => {
    class FakeEventSource {
      static instances: FakeEventSource[] = [];
      readyState = 1;
      listeners = new Map<string, Set<(e: MessageEvent) => void>>();
      onerror: ((e: Event) => void) | null = null;
      constructor(public url: string) {
        FakeEventSource.instances.push(this);
      }
      addEventListener(type: string, fn: (e: MessageEvent) => void): void {
        if (!this.listeners.has(type)) this.listeners.set(type, new Set());
        this.listeners.get(type)?.add(fn);
      }
      removeEventListener(type: string, fn: (e: MessageEvent) => void): void {
        this.listeners.get(type)?.delete(fn);
      }
      emit(type: string, data: string): void {
        const event = { data, lastEventId: "" } as MessageEvent;
        for (const fn of this.listeners.get(type) || []) fn(event);
      }
      close(): void {
        this.readyState = 2;
      }
    }
    vi.stubGlobal("EventSource", FakeEventSource);
    const want = JSON.stringify({
      issuer: "did:key:zBuyer",
      payload: {
        intent_id: "int_buyer_want",
        kind: "want",
        slug: "need-kurta",
        title: "Need kurta",
        summary: "",
        lang: "en",
        categories: ["clothing"],
        conversation_address: "did:key:zConv",
        status: "active",
        want: {
          description: { lang: "en", text: "Need a kurta" },
          area: { kind: "named", label: "Near the market" },
          window: { earliest_secs: NOW, latest_secs: NOW + 3_600 },
          closes_at_secs: NOW + 3_600,
          gives: [{ kind: "currency", methods: ["cash"] }],
          budget: { currency: "INR", max_minor: 50_000 },
        },
      },
    });
    const item = notification({
      id: "offerer_form",
      role: "offerer",
      own_intent_id: "int_own_offer",
      matched: want,
      key: {
        want_id: "int_buyer_want",
        offering_id: "int_own_offer",
        offering_record_id: "rec_own_offer",
      },
    });
    stubRpc({
      "inbox.list": () => ({ items: [item], unseen: 1 }),
      "exchange.sources": () => ({
        sources: [{ did: "did:key:zEx", label: "Crafted Guild" }],
      }),
      "inbox.mutes": () => ({ mutes: [] }),
      "intent.get": () => ({ envelope: offeringEnvelope("int_own_offer", "My kurta") }),
    });
    startFeed();
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".want-hit-bid")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".want-hit-bid")!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    const scope = host.querySelector<HTMLInputElement>(".quote-scope-input")!;
    scope.value = "Keep this text";
    FakeEventSource.instances[0].emit("ready", "");
    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n2" }),
    );
    await new Promise((resolve) => setTimeout(resolve, 220));
    await vi.waitFor(() => expect(host.querySelector(".match-new-matches")).not.toBeNull());
    const pending = host.querySelector<HTMLButtonElement>(".match-new-matches")!;
    expect(pending.disabled).toBe(true);
    pending.click();
    expect(host.querySelector(".quote-form")).not.toBeNull();
    expect(host.querySelector<HTMLInputElement>(".quote-scope-input")?.value).toBe("Keep this text");
    host.remove();
  });

  it("updates a card after Mark seen and Stop matches without reloading the list", async () => {
    const first = notification({
      id: "first",
      own_intent_id: "int_a",
      key: { want_id: "int_a", offering_id: "int_offer_1", offering_record_id: "rec_1" },
    });
    const second = notification({
      id: "second",
      own_intent_id: "int_b",
      key: { want_id: "int_b", offering_id: "int_offer_2", offering_record_id: "rec_2" },
    });
    const own: Record<string, string> = {
      int_a: wantEnvelope("int_a", "First want", NOW + 3_600),
      int_b: wantEnvelope("int_b", "Second want", NOW + 3_600),
    };
    const mutes: string[] = [];
    const calls = stubRpc({
      "inbox.list": (params) =>
        params.after === "cursor_1"
          ? { items: [second], unseen: 2 }
          : { items: [first], unseen: 2, next_after: "cursor_1" },
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [...mutes] }),
      "intent.get": (params) => ({ envelope: own[String(params.intent_id)] }),
      "inbox.mark-seen": () => ({}),
      "inbox.mute": (params) => {
        mutes.push(String(params.intent_id));
        return {};
      },
    });
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".match-show-more")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".match-show-more")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(2));
    const listCalls = () => calls.filter((call) => call.method === "inbox.list").length;
    expect(listCalls()).toBe(2);

    host.querySelector<HTMLButtonElement>('.match-item[data-id="first"] .match-mark-seen')!.click();
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLElement>('.match-item[data-id="first"]')?.dataset.seen).toBe("true"),
    );
    const firstCard = host.querySelector<HTMLElement>('.match-item[data-id="first"]')!;
    expect(firstCard.querySelector(".match-seen")).not.toBeNull();
    expect(firstCard.querySelector(".match-mark-seen")).toBeNull();
    expect(listCalls()).toBe(2);

    host.querySelector<HTMLButtonElement>('.match-item[data-id="second"] .match-mute')!.click();
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLElement>('.match-item[data-id="second"] .match-muted')).not.toBeNull(),
    );
    await vi.waitFor(() =>
      expect(host.querySelector('.match-muted-row[data-intent-id="int_b"]')).not.toBeNull(),
    );
    expect(listCalls(), "the list was not reloaded").toBe(2);
  });

  it("shows New matches when a refresh finishes after a bid form opened", async () => {
    class FakeEventSource {
      static instances: FakeEventSource[] = [];
      readyState = 1;
      listeners = new Map<string, Set<(e: MessageEvent) => void>>();
      onerror: ((e: Event) => void) | null = null;
      constructor(public url: string) {
        FakeEventSource.instances.push(this);
      }
      addEventListener(type: string, fn: (e: MessageEvent) => void): void {
        if (!this.listeners.has(type)) this.listeners.set(type, new Set());
        this.listeners.get(type)?.add(fn);
      }
      removeEventListener(type: string, fn: (e: MessageEvent) => void): void {
        this.listeners.get(type)?.delete(fn);
      }
      emit(type: string, data: string): void {
        const event = { data, lastEventId: "" } as MessageEvent;
        for (const fn of this.listeners.get(type) || []) fn(event);
      }
      close(): void {
        this.readyState = 2;
      }
    }
    vi.stubGlobal("EventSource", FakeEventSource);
    const want = JSON.stringify({
      issuer: "did:key:zBuyer",
      payload: {
        intent_id: "int_buyer_want",
        kind: "want",
        slug: "need-kurta",
        title: "Need kurta",
        summary: "",
        lang: "en",
        categories: ["clothing"],
        conversation_address: "did:key:zConv",
        status: "active",
        want: {
          description: { lang: "en", text: "Need a kurta" },
          area: { kind: "named", label: "Near the market" },
          window: { earliest_secs: NOW, latest_secs: NOW + 3_600 },
          closes_at_secs: NOW + 3_600,
          gives: [{ kind: "currency", methods: ["cash"] }],
          budget: { currency: "INR", max_minor: 50_000 },
        },
      },
    });
    const item = notification({
      id: "offerer_form",
      role: "offerer",
      own_intent_id: "int_own_offer",
      matched: want,
      key: {
        want_id: "int_buyer_want",
        offering_id: "int_own_offer",
        offering_record_id: "rec_own_offer",
      },
    });
    let listCalls = 0;
    let release: (() => void) | null = null;
    const results: Record<string, unknown> = {
      "exchange.sources": { sources: [{ did: "did:key:zEx", label: "Crafted Guild" }] },
      "inbox.mutes": { mutes: [] },
      "intent.get": { envelope: offeringEnvelope("int_own_offer", "My kurta") },
    };
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        const body = JSON.parse(String(init.body)) as { method: string };
        if (body.method === "inbox.list") {
          listCalls += 1;
          if (listCalls === 2) {
            await new Promise<void>((resolve) => {
              release = resolve;
            });
          }
          return { ok: true, json: async () => ({ result: { items: [item], unseen: 1 } }) };
        }
        return { ok: true, json: async () => ({ result: results[body.method] }) };
      }),
    );
    startFeed();
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".want-hit-bid")).not.toBeNull());
    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n2" }),
    );
    await vi.waitFor(() => expect(listCalls).toBe(2));
    host.querySelector<HTMLButtonElement>(".want-hit-bid")!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    host.querySelector<HTMLInputElement>(".quote-scope-input")!.value = "Typed while loading";
    release!();
    await vi.waitFor(() => expect(host.querySelector(".match-new-matches")).not.toBeNull());
    expect(host.querySelector(".quote-form")).not.toBeNull();
    expect(host.querySelector<HTMLInputElement>(".quote-scope-input")?.value).toBe("Typed while loading");
    host.remove();
  });
});
