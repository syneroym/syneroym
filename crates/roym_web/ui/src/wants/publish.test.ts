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

describe("publishing a want", () => {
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
