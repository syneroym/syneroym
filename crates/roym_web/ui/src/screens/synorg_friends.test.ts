import { afterEach, describe, expect, it, vi } from "vitest";
import { stubRpc } from "../testing/stub-rpc";
import type { ExchangeSettings } from "./synorg_exchange";
import { buildFriendsPanel } from "./synorg_friends";

afterEach(() => {
  vi.unstubAllGlobals();
});

function settings(friends: ExchangeSettings["friends"], maxHops = 1): ExchangeSettings {
  return { friends, max_hops: maxHops } as ExchangeSettings;
}

function add(root: HTMLElement, address: string, label = ""): void {
  root.querySelector<HTMLInputElement>(".friend-address")!.value = address;
  root.querySelector<HTMLInputElement>(".friend-label")!.value = label;
  root.querySelector<HTMLButtonElement>("button.add-friend")!.click();
}

describe("the friend exchanges editor", () => {
  it("adds and removes friends, at most four of them", () => {
    const panel = buildFriendsPanel(settings([{ address: "did:key:zA", label: "A" }]));
    for (const name of ["B", "C", "D", "E"]) add(panel.root, `did:key:z${name}`, name);
    expect(panel.friends().map((friend) => friend.label)).toEqual(["A", "B", "C", "D"]);
    expect(panel.root.querySelector(".friend-status")?.textContent).toContain("4");

    panel.root.querySelector<HTMLButtonElement>("button.remove-friend")!.click();
    expect(panel.friends().map((friend) => friend.label)).toEqual(["B", "C", "D"]);
  });

  it("refuses an address that is not a did:key and keeps a friend once", () => {
    const panel = buildFriendsPanel(settings([]));
    add(panel.root, "https://example.org");
    expect(panel.friends()).toEqual([]);
    add(panel.root, "did:key:zA");
    add(panel.root, "did:key:zA");
    expect(panel.friends()).toHaveLength(1);
  });

  it("keeps the Ask friends too choice", () => {
    expect(buildFriendsPanel(settings([], 0)).maxHops()).toBe(0);
    const panel = buildFriendsPanel(settings([], 1));
    expect(panel.maxHops()).toBe(1);
    panel.root.querySelector<HTMLInputElement>(".friends-ask-too")!.checked = false;
    expect(panel.maxHops()).toBe(0);
  });

  it("checks a friend and shows what it answers", async () => {
    const calls = stubRpc({ "exchange.probe-info": () => ({ name: "River Guild" }) });
    const panel = buildFriendsPanel(settings([{ address: "did:key:zA", label: "" }]));
    panel.root.querySelector<HTMLButtonElement>("button.check-friend")!.click();
    await vi.waitFor(() =>
      expect(panel.root.querySelector(".friend-check-answer")?.textContent).toContain("River Guild"),
    );
    expect(calls.map((call) => [call.method, call.params])).toEqual([
      ["exchange.probe-info", { did: "did:key:zA" }],
    ]);
  });
});
