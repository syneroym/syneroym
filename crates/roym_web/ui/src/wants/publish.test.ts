import { afterEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { buildWantPublish } from "./publish";

const HIT = {
  intent_id: "int_offer",
  record_id: "rec_offer",
  issuer: "did:key:zSeller",
  title: "Cotton kurta",
  summary: "",
  lang: "en",
  translations: [],
  categories: ["clothing"],
  conversation_address: "did:key:zConv",
  status: "active",
  verified: true,
  revocation_status: "good",
  age_secs: 1,
  sources: [],
  versions_differ: false,
  area_match: { kind: "remote" },
};

afterEach(async () => {
  vi.unstubAllGlobals();
  await activate("en");
});

const WANT_WITH_NOTIFY = {
  envelope: JSON.stringify({ payload: { inbox_address: "did:key:zInbox" } }),
};

async function publishRows(handlers: Record<string, (params: unknown) => unknown>) {
  const calls = stubRpc({
    "exchange.sources": () => ({
      sources: [{ did: "did:key:zExchange", label: "Guild Exchange" }],
    }),
    ...handlers,
  });
  const host = document.createElement("div");
  host.appendChild(buildWantPublish("int_want"));
  await vi.waitFor(() =>
    expect(host.querySelectorAll<HTMLInputElement>(".want-publish-source")).toHaveLength(1),
  );
  return { host, calls };
}

describe("publishing a want", () => {
  it("names the friend exchanges a want with notify also reaches", async () => {
    const { host } = await publishRows({
      "intent.get": () => WANT_WITH_NOTIFY,
      "exchange.probe-info": () => ({
        friends: [{ address: "did:key:zFar", label: "Far Exchange" }, { address: "did:key:zB" }],
      }),
    });
    await vi.waitFor(() =>
      expect(host.querySelector(".want-publish-friends")?.textContent).toBe(
        "Also passes wants to: Far Exchange, did:key:zB",
      ),
    );
  });

  it("says so when the friends cannot be read, and asks nothing without notify", async () => {
    const failed = await publishRows({
      "intent.get": () => WANT_WITH_NOTIFY,
      "exchange.probe-info": () => {
        throw new Error("off");
      },
    });
    await vi.waitFor(() =>
      expect(failed.host.querySelector(".want-publish-friends")?.textContent).toContain(
        "Could not read",
      ),
    );
    const quiet = await publishRows({
      "intent.get": () => ({ envelope: JSON.stringify({ payload: {} }) }),
    });
    await vi.waitFor(() => expect(quiet.calls.some((c) => c.method === "intent.get")).toBe(true));
    expect(quiet.calls.some((c) => c.method === "exchange.probe-info")).toBe(false);
    expect(quiet.host.querySelector(".want-publish-friends")).toBeNull();
  });

  it("shows First matches from a published_only find after a successful publish", async () => {
    const calls = stubRpc({
      "exchange.sources": () => ({
        sources: [{ did: "did:key:zExchange", label: "Guild Exchange" }],
      }),
      "exchange.publish-to-source": () => ({ intent_id: "int_want" }),
      "exchange.find-for-want": () => ({
        run_id: "run_1",
        outcomes: [{ source: "did:key:zExchange", verified: 1, refused: 0, truncated: false }],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    host.appendChild(buildWantPublish("int_want"));
    await vi.waitFor(() =>
      expect(host.querySelectorAll<HTMLInputElement>(".want-publish-source")).toHaveLength(1),
    );
    host.querySelector<HTMLInputElement>(".want-publish-source")!.checked = true;
    host.querySelector<HTMLButtonElement>(".want-publish-submit")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());
    expect(host.querySelector(".first-matches-heading")?.textContent).toBe("First matches");
    const publishAt = calls.findIndex((call) => call.method === "exchange.publish-to-source");
    const findAt = calls.findIndex((call) => call.method === "exchange.find-for-want");
    expect(findAt).toBeGreaterThan(publishAt);
    expect(calls[findAt].params).toEqual({ intent_id: "int_want", published_only: true });
    expect(host.querySelector(".hit-title")?.textContent).toBe("Cotton kurta");
  });
});
