import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { _resetForTest, startFeed } from "../events";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { createMatchesBadge } from "./badge";

type EventListenerFn = (e: MessageEvent) => void;

class FakeEventSource {
  static instances: FakeEventSource[] = [];
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSED = 2;

  url: string;
  readyState = FakeEventSource.OPEN;
  listeners = new Map<string, Set<EventListenerFn>>();
  onerror: ((e: Event) => void) | null = null;

  constructor(url: string) {
    this.url = url;
    FakeEventSource.instances.push(this);
  }

  addEventListener(type: string, fn: EventListenerFn): void {
    if (!this.listeners.has(type)) this.listeners.set(type, new Set());
    this.listeners.get(type)?.add(fn);
  }

  removeEventListener(type: string, fn: EventListenerFn): void {
    this.listeners.get(type)?.delete(fn);
  }

  emit(type: string, data: string, lastEventId = ""): void {
    const event = { data, lastEventId } as MessageEvent;
    for (const fn of this.listeners.get(type) || []) fn(event);
  }

  close(): void {
    this.readyState = FakeEventSource.CLOSED;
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
  vi.unstubAllGlobals();
});

describe("the Matches badge", () => {
  it("shows the unseen count and refreshes on an inbox.match feed event and a screen change", async () => {
    let unseen = 2;
    const calls = stubRpc({
      "inbox.list": () => ({ items: [], unseen }),
    });
    const badge = createMatchesBadge();
    try {
      await vi.waitFor(() => expect(badge.element.textContent).toBe("2"));
      expect(badge.element.hidden).toBe(false);
      expect(calls.filter((call) => call.method === "inbox.list")).toHaveLength(1);

      startFeed();
      const feed = FakeEventSource.instances[0];
      expect(feed).toBeDefined();
      unseen = 3;
      feed.emit("change", JSON.stringify({ kind: "inbox.match", subject: "int_w", item: "n2" }));
      await new Promise((resolve) => setTimeout(resolve, 220));
      await vi.waitFor(() => expect(badge.element.textContent).toBe("3"));
      expect(badge.element.hidden).toBe(false);

      unseen = 0;
      window.dispatchEvent(new Event("roym-matches-changed"));
      await vi.waitFor(() => expect(badge.element.hidden).toBe(true));
      expect(badge.element.textContent).toBe("");
    } finally {
      badge.stop();
    }
  });
});
