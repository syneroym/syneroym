import { afterEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { buildFindOfferings } from "./find_offerings";

afterEach(async () => {
  vi.unstubAllGlobals();
  await activate("en");
});

const HIT = {
  intent_id: "int_1",
  record_id: "rec_1",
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

describe("Find offerings", () => {
  it("shows the notice, calls find-for-want, draws the hits and the cut message", async () => {
    const calls = stubRpc({
      "exchange.find-for-want": () => ({
        run_id: "run_1",
        outcomes: [
          { source: "did:key:s1", verified: 1, refused: 0, truncated: true },
        ],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    host.appendChild(buildFindOfferings("int_w"));
    expect(host.querySelector<HTMLElement>(".find-offerings-notice")!.hidden).toBe(true);
    host.querySelector<HTMLButtonElement>(".want-find-button")!.click();
    expect(host.querySelector<HTMLElement>(".find-offerings-notice")!.hidden).toBe(false);
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());
    expect(calls.find((call) => call.method === "exchange.find-for-want")?.params).toEqual({
      intent_id: "int_w",
    });
    expect(host.querySelector(".find-offerings-notice")?.textContent).toContain(
      "every exchange you use",
    );
    expect(host.querySelector(".hit-remote")?.textContent).toBe("Remote");
    expect(host.querySelector(".find-offerings-truncated")?.textContent).toContain(
      "More results exist",
    );
  });
});
