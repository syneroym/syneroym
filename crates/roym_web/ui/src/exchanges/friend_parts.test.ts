import { afterAll, afterEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { renderFriendParts } from "./friend_parts";
import { exchangeName, rememberFriends } from "./exchange_names";
import type { MergedHit, SourceOutcome } from "./search";

type Browse = (options: { source: string }) => { setText: () => Promise<void> };
const createExchangeBrowse = vi.fn<Browse>(() => ({
  setText: vi.fn(async () => undefined),
}));
vi.mock("../shop/exchange_browse", () => ({
  createExchangeBrowse: (options: { source: string }) => createExchangeBrowse(options),
}));

afterEach(() => {
  createExchangeBrowse.mockClear();
});
afterAll(async () => {
  await activate("en");
});

const ASKED = "did:key:zAsked";
const BOB = { address: "did:key:zBob", label: "Bob" };
const CARA = { address: "did:key:zCara", label: "" };

function outcome(parts: SourceOutcome["parts"], friends = [BOB, CARA]): SourceOutcome {
  return {
    source: ASKED,
    kind: "ok",
    verified: 0,
    refused: 0,
    truncated: false,
    friends,
    parts,
  };
}

function ok(source: string, truncated = false) {
  return { source, outcome: "ok", truncated };
}

function draw(value: SourceOutcome, hits: MergedHit[] = [], hitsTruncated = false): HTMLElement {
  const host = document.createElement("div");
  renderFriendParts(host, value, { hits, hitsTruncated }, () => ({ text: "hedge" }));
  return host;
}

function words(host: HTMLElement): string[] {
  return [...host.querySelectorAll(".friend-part-words")].map((line) => line.textContent ?? "");
}

describe("friend lines", () => {
  it("draws nothing when every friend answered in full", () => {
    expect(draw(outcome([ok(BOB.address), ok(CARA.address)])).childElementCount).toBe(0);
  });

  it("names a friend that did not answer and why", () => {
    const host = draw(
      outcome([{ source: BOB.address, outcome: "timed-out", truncated: false }, ok(CARA.address)]),
    );
    expect(words(host)).toHaveLength(1);
    expect(words(host)[0]).toContain("Bob");
    expect(words(host)[0]).toContain("did not answer in time");
  });

  it("says a friend with a cut part has more results, not that it failed", () => {
    const host = draw(outcome([ok(BOB.address, true), ok(CARA.address)]));
    expect(words(host)).toHaveLength(1);
    expect(words(host)[0]).toContain("has more results");
    expect(words(host)[0]).not.toMatch(/fail|refused|could not|did not/i);
  });

  it("offers a direct search of friends that were not asked", () => {
    const host = draw(outcome([]));
    expect(words(host)).toHaveLength(2);
    expect(words(host)[0]).toContain("was not searched");
    expect(host.querySelectorAll("button.search-friend")).toHaveLength(2);
  });

  it("says where friend results are when own results fill the page", () => {
    const value = outcome([ok(BOB.address)], [BOB]);
    expect(draw(value, [], false).childElementCount).toBe(0);
    const full = draw(value, [], true);
    expect(full.querySelector(".friends-after-own")).not.toBeNull();
    expect(full.querySelectorAll("button.search-friend")).toHaveLength(1);
    const through = { sources: [{ source: BOB.address, via: ASKED }] } as unknown as MergedHit;
    expect(draw(value, [through], true).childElementCount).toBe(0);
  });

  it("searches a friend directly, without adding it to the person's list", async () => {
    const host = draw(outcome([], [BOB]));
    host.querySelector<HTMLButtonElement>("button.search-friend")!.click();
    await vi.waitFor(() => expect(createExchangeBrowse).toHaveBeenCalledTimes(1));
    expect(createExchangeBrowse.mock.calls[0]).toEqual([
      expect.objectContaining({ source: BOB.address }),
    ]);
  });

  it("shows a remote label with a short address and keeps it per answering exchange", () => {
    const askedA = "did:key:zAskedA";
    const askedB = "did:key:zAskedB";
    const friend = "did:key:h7wy1f7qpqh89eo5km8ugxk4rptd9m4h5mnqo6zt1mb59ooj4t9hx4sy";
    rememberFriends([
      { source: askedA, friends: [{ address: friend, label: "Well Known" }] },
      { source: askedB, friends: [{ address: friend, label: "Other Name" }] },
    ]);
    expect(exchangeName(friend, askedA)).toBe("Well Known (did:key:h…4t9hx4sy)");
    expect(exchangeName(friend, askedB)).toBe("Other Name (did:key:h…4t9hx4sy)");
    expect(exchangeName(friend)).toBe("did:key:h…4t9hx4sy");
  });

  it("speaks Hindi", async () => {
    await activate("hi");
    const host = draw(outcome([ok(BOB.address, true)]));
    expect(words(host)[0]).toContain("और भी नतीजे");
    expect(host.querySelector("button.search-friend")?.textContent).toBe("इस मित्र में खोजें");
  });
});
