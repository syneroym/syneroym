import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { _resetForTest, startFeed } from "../events";
import { activate } from "../i18n/i18n";
import { setTabOpener } from "../navigation";
import { stubRpc } from "../testing/stub-rpc";
import { renderMatches } from "./screen";

const NOW = Math.floor(Date.now() / 1000);

function offerEnvelope(title: string): string {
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
      price: { currency: "INR", model: "fixed", amount_minor: 60_000, tax_included: true },
      accepts: [],
      images: [],
      attributes: [],
      variants: [],
      links: [],
    },
  });
}

function wantEnvelope(intentId: string, title: string): string {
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
      status: "active",
      want: {
        closes_at_secs: NOW + 3_600,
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
    matched: offerEnvelope("Cotton kurta"),
    source_exchange: "did:key:zEx",
    caller: "did:key:zEx",
    received_at_secs: NOW,
    valid_until_secs: NOW + 3_600,
    seen: false,
    ...overrides,
  };
}

function offererMatch(id: string): Record<string, unknown> {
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
  return notification({
    id,
    role: "offerer",
    own_intent_id: "int_own_offer",
    matched: want,
    key: {
      want_id: "int_buyer_want",
      offering_id: "int_own_offer",
      offering_record_id: "rec_own_offer",
    },
  });
}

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

beforeEach(async () => {
  await activate("en");
  FakeEventSource.instances = [];
  _resetForTest();
  vi.stubGlobal("EventSource", FakeEventSource);
});

afterEach(() => {
  _resetForTest();
  setTabOpener(null);
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the Matches screen actions", () => {
  it("mutes every card of one intent and unmutes without reloading the list", async () => {
    const first = notification({
      id: "same_1",
      own_intent_id: "int_same",
      key: { want_id: "int_same", offering_id: "int_offer_1", offering_record_id: "rec_1" },
    });
    const second = notification({
      id: "same_2",
      own_intent_id: "int_same",
      key: { want_id: "int_same", offering_id: "int_offer_2", offering_record_id: "rec_2" },
    });
    const other = notification({
      id: "other",
      own_intent_id: "int_other",
      key: { want_id: "int_other", offering_id: "int_offer_3", offering_record_id: "rec_3" },
    });
    const own: Record<string, string> = {
      int_same: wantEnvelope("int_same", "Same want"),
      int_other: wantEnvelope("int_other", "Other want"),
    };
    const mutes: string[] = [];
    const calls = stubRpc({
      "inbox.list": (params) =>
        params.after === "cursor_1"
          ? { items: [other], unseen: 3 }
          : { items: [first, second], unseen: 3, next_after: "cursor_1" },
      "exchange.sources": () => ({ sources: [] }),
      "inbox.mutes": () => ({ mutes: [...mutes] }),
      "intent.get": (params) => ({ envelope: own[String(params.intent_id)] }),
      "inbox.mark-seen": () => ({}),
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
    await vi.waitFor(() => expect(host.querySelector(".match-show-more")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".match-show-more")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(3));
    const listCalls = () => calls.filter((call) => call.method === "inbox.list").length;
    expect(listCalls()).toBe(2);

    host.querySelector<HTMLButtonElement>('.match-item[data-id="same_1"] .match-mute')!.click();
    await vi.waitFor(() =>
      expect(host.querySelector('.match-item[data-id="same_1"] .match-muted')).not.toBeNull(),
    );
    expect(host.querySelector('.match-item[data-id="same_2"] .match-muted')).not.toBeNull();
    expect(host.querySelector('.match-item[data-id="same_2"] .match-mute')).toBeNull();
    expect(host.querySelector('.match-item[data-id="other"] .match-mute')).not.toBeNull();
    expect(host.querySelector(".match-new-matches")).toBeNull();
    expect(listCalls()).toBe(2);

    host.querySelector<HTMLButtonElement>(".match-unmute")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector('.match-item[data-id="same_1"] .match-mute')).not.toBeNull(),
    );
    expect(host.querySelector('.match-item[data-id="same_2"] .match-mute')).not.toBeNull();
    expect(host.querySelector(".match-muted-row")).toBeNull();
    expect(host.querySelector(".match-new-matches")).toBeNull();
    expect(listCalls()).toBe(2);
  });

  it("keeps a bid form opened while New matches is loading", async () => {
    const first = offererMatch("offerer");
    const extra = notification({
      id: "extra",
      own_intent_id: "int_extra",
      key: { want_id: "int_extra", offering_id: "int_offer_9", offering_record_id: "rec_9" },
    });
    let listCalls = 0;
    let release: (() => void) | null = null;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        const body = JSON.parse(String(init.body)) as { method: string; params?: { after?: string } };
        if (body.method === "inbox.list") {
          listCalls += 1;
          if (listCalls === 3) {
            await new Promise<void>((resolve) => {
              release = resolve;
            });
          }
          if (body.params?.after === "cursor_1") {
            return { ok: true, json: async () => ({ result: { items: [extra], unseen: 2 } }) };
          }
          return {
            ok: true,
            json: async () => ({
              result: { items: [first], unseen: 2, next_after: "cursor_1" },
            }),
          };
        }
        if (body.method === "exchange.sources") {
          return {
            ok: true,
            json: async () => ({ result: { sources: [{ did: "did:key:zEx", label: "Crafted Guild" }] } }),
          };
        }
        if (body.method === "inbox.mutes") {
          return { ok: true, json: async () => ({ result: { mutes: [] } }) };
        }
        if (body.method === "intent.get") {
          const envelope = (body.params as { intent_id?: string }).intent_id === "int_own_offer"
            ? offeringEnvelope("int_own_offer", "My kurta")
            : wantEnvelope("int_extra", "Extra want");
          return { ok: true, json: async () => ({ result: { envelope } }) };
        }
        return { ok: true, json: async () => ({ result: {} }) };
      }),
    );
    startFeed();
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".want-hit-bid")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".match-show-more")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(2));
    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n2" }),
    );
    await vi.waitFor(() => expect(host.querySelector(".match-new-matches")).not.toBeNull());
    host.querySelector<HTMLButtonElement>(".match-new-matches")!.click();
    await vi.waitFor(() => expect(listCalls).toBe(3));
    host.querySelector<HTMLButtonElement>(".want-hit-bid")!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    host.querySelector<HTMLInputElement>(".quote-scope-input")!.value = "Typed during load";
    release!();
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLButtonElement>(".match-new-matches")?.disabled).toBe(true),
    );
    expect(host.querySelector(".quote-form")).not.toBeNull();
    expect(host.querySelector<HTMLInputElement>(".quote-scope-input")?.value).toBe("Typed during load");
    host.remove();
  });

  it("loads the list again when an inbox.match event was held by an open bid form", async () => {
    const first = offererMatch("offerer");
    const second = notification({
      id: "later",
      own_intent_id: "int_later",
      key: { want_id: "int_later", offering_id: "int_offer_later", offering_record_id: "rec_later" },
    });
    let listCalls = 0;
    let release: (() => void) | null = null;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        const body = JSON.parse(String(init.body)) as {
          method: string;
          params?: { intent_id?: string };
        };
        if (body.method === "inbox.list") {
          listCalls += 1;
          if (listCalls === 2) {
            await new Promise<void>((resolve) => {
              release = resolve;
            });
            return {
              ok: true,
              json: async () => ({ result: { items: [first], unseen: 1 } }),
            };
          }
          const items = listCalls === 1 ? [first] : [first, second];
          return {
            ok: true,
            json: async () => ({
              result: { items, unseen: items.length },
            }),
          };
        }
        if (body.method === "exchange.sources") {
          return { ok: true, json: async () => ({ result: { sources: [] } }) };
        }
        if (body.method === "inbox.mutes") {
          return { ok: true, json: async () => ({ result: { mutes: [] } }) };
        }
        if (body.method === "intent.get") {
          const envelope =
            body.params?.intent_id === "int_own_offer"
              ? offeringEnvelope("int_own_offer", "My kurta")
              : wantEnvelope("int_later", "Later want");
          return { ok: true, json: async () => ({ result: { envelope } }) };
        }
        return { ok: true, json: async () => ({ result: {} }) };
      }),
    );
    startFeed();
    const host = document.createElement("div");
    document.body.appendChild(host);
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelector(".want-hit-bid")).not.toBeNull());
    expect(listCalls).toBe(1);

    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n1" }),
    );
    await vi.waitFor(() => expect(listCalls).toBe(2));

    host.querySelector<HTMLButtonElement>(".want-hit-bid")!.click();
    await vi.waitFor(() => expect(host.querySelector(".quote-form")).not.toBeNull());
    FakeEventSource.instances[0].emit(
      "change",
      JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n2" }),
    );
    await vi.waitFor(() => expect(host.querySelector(".match-new-matches")).not.toBeNull());

    host.querySelector<HTMLButtonElement>(".cancel-quote-button")!.click();
    expect(host.querySelector(".quote-form")).toBeNull();
    release!();
    await vi.waitFor(() =>
      expect(host.querySelector('.match-item[data-id="later"]')).not.toBeNull(),
    );
    expect(listCalls).toBeGreaterThanOrEqual(3);
    host.remove();
  });

  it("shows each muted row once when two mutes overlap", async () => {
    const first = notification({
      id: "a",
      own_intent_id: "int_a",
      key: { want_id: "int_a", offering_id: "int_offer_1", offering_record_id: "rec_1" },
    });
    const second = notification({
      id: "b",
      own_intent_id: "int_b",
      key: { want_id: "int_b", offering_id: "int_offer_2", offering_record_id: "rec_2" },
    });
    const own: Record<string, string> = {
      int_a: wantEnvelope("int_a", "Want A"),
      int_b: wantEnvelope("int_b", "Want B"),
    };
    const mutes: string[] = [];
    let muteListCalls = 0;
    const held: Array<() => void> = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        const body = JSON.parse(String(init.body)) as {
          method: string;
          params?: { intent_id?: string };
        };
        if (body.method === "inbox.list") {
          return { ok: true, json: async () => ({ result: { items: [first, second], unseen: 2 } }) };
        }
        if (body.method === "exchange.sources") {
          return { ok: true, json: async () => ({ result: { sources: [] } }) };
        }
        if (body.method === "intent.get") {
          const envelope = own[String(body.params?.intent_id)];
          return { ok: true, json: async () => ({ result: { envelope } }) };
        }
        if (body.method === "inbox.mute") {
          mutes.push(String(body.params?.intent_id));
          return { ok: true, json: async () => ({ result: {} }) };
        }
        if (body.method === "inbox.mutes") {
          muteListCalls += 1;
          if (muteListCalls >= 2) {
            await new Promise<void>((resolve) => {
              held.push(resolve);
            });
          }
          return { ok: true, json: async () => ({ result: { mutes: [...mutes] } }) };
        }
        return { ok: true, json: async () => ({ result: {} }) };
      }),
    );
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(2));
    host.querySelector<HTMLButtonElement>('.match-item[data-id="a"] .match-mute')!.click();
    host.querySelector<HTMLButtonElement>('.match-item[data-id="b"] .match-mute')!.click();
    await vi.waitFor(() => expect(held).toHaveLength(2));
    held[0]();
    held[1]();
    await vi.waitFor(() => expect(host.querySelectorAll(".match-muted-row")).toHaveLength(2));
    const ids = [...host.querySelectorAll<HTMLElement>(".match-muted-row")].map(
      (row) => row.dataset.intentId,
    );
    expect(ids.sort()).toEqual(["int_a", "int_b"]);
  });

  it("keeps the newer mutes when an older answer arrives last", async () => {
    const first = notification({
      id: "a",
      own_intent_id: "int_a",
      key: { want_id: "int_a", offering_id: "int_offer_1", offering_record_id: "rec_1" },
    });
    const second = notification({
      id: "b",
      own_intent_id: "int_b",
      key: { want_id: "int_b", offering_id: "int_offer_2", offering_record_id: "rec_2" },
    });
    const own: Record<string, string> = {
      int_a: wantEnvelope("int_a", "Want A"),
      int_b: wantEnvelope("int_b", "Want B"),
    };
    const mutes: string[] = [];
    let muteListCalls = 0;
    let intentGets = 0;
    const held: Array<() => void> = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        const body = JSON.parse(String(init.body)) as {
          method: string;
          params?: { intent_id?: string };
        };
        if (body.method === "inbox.list") {
          return {
            ok: true,
            json: async () => ({ result: { items: [first, second], unseen: 2 } }),
          };
        }
        if (body.method === "exchange.sources") {
          return { ok: true, json: async () => ({ result: { sources: [] } }) };
        }
        if (body.method === "intent.get") {
          intentGets += 1;
          const envelope = own[String(body.params?.intent_id)];
          return { ok: true, json: async () => ({ result: { envelope } }) };
        }
        if (body.method === "inbox.mute") {
          mutes.push(String(body.params?.intent_id));
          return { ok: true, json: async () => ({ result: {} }) };
        }
        if (body.method === "inbox.mutes") {
          muteListCalls += 1;
          const callNumber = muteListCalls;
          if (callNumber >= 2) {
            await new Promise<void>((resolve) => {
              held.push(resolve);
            });
          }
          const answer =
            callNumber === 2 ? ["int_a"] : callNumber === 3 ? ["int_a", "int_b"] : [];
          return { ok: true, json: async () => ({ result: { mutes: answer } }) };
        }
        return { ok: true, json: async () => ({ result: {} }) };
      }),
    );
    const host = document.createElement("div");
    await renderMatches(host);
    await vi.waitFor(() => expect(host.querySelectorAll(".match-item")).toHaveLength(2));

    host.querySelector<HTMLButtonElement>('.match-item[data-id="a"] .match-mute')!.click();
    host.querySelector<HTMLButtonElement>('.match-item[data-id="b"] .match-mute')!.click();
    await vi.waitFor(() => expect(held).toHaveLength(2));

    held[1]();
    await vi.waitFor(() => expect(host.querySelectorAll(".match-muted-row")).toHaveLength(2));
    expect(host.querySelector('.match-item[data-id="b"] .match-muted')).not.toBeNull();

    const getsBefore = intentGets;
    held[0]();
    await vi.waitFor(() => expect(intentGets).toBeGreaterThan(getsBefore));
    expect(host.querySelector('.match-item[data-id="a"] .match-muted')).not.toBeNull();
    expect(host.querySelector('.match-item[data-id="b"] .match-muted')).not.toBeNull();
    expect(host.querySelector('.match-item[data-id="b"] .match-mute')).toBeNull();
    expect(host.querySelectorAll(".match-muted-row")).toHaveLength(2);
  });
});
