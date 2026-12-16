import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { activate } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import { renderDirectory } from "./directory";
import { answerFor, checkFor, resultFor } from "../testing/shop";

const SOURCE = "did:key:zDirectory";
const NOW = Math.floor(Date.now() / 1000);

const VERDICT = {
  kind: "verdict" as const,
  issuer_did: "did:key:zIssuer",
  state: "valid" as const,
  credential_record_id: "rec_c",
  issuer: "did:key:zIssuer",
  synorg_name: "Canned Guild",
  scope: { categories: ["clothing"], area: [] },
  expires_at_secs: NOW + 86_400,
  revocations_checked_as_of_secs: NOW,
};

beforeEach(async () => {
  await activate("en");
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function stubDirectory() {
  let browses = 0;
  stubRpc({
    "directory.sources": () => ({
      sources: [{ did: SOURCE, label: "Canned Guild" }],
    }),
    "directory.browse-source": () => {
      browses += 1;
      const result = resultFor("int_1");
      return {
        answer: answerFor([result]),
        checks: [checkFor("int_1", { membership: VERDICT })],
      };
    },
  });
  return () => browses;
}

async function openBrowse(host: HTMLElement): Promise<void> {
  await renderDirectory(host);
  const select = host.querySelector<HTMLSelectElement>(".directory-search-in")!;
  select.value = SOURCE;
  select.dispatchEvent(new Event("change"));
  await vi.waitFor(() => expect(host.querySelector(".shop-result")).not.toBeNull());
}

describe("directory browse", () => {
  it("offers each source in a Search in choice", async () => {
    stubDirectory();
    const host = document.createElement("div");
    await renderDirectory(host);
    const select = host.querySelector<HTMLSelectElement>(".directory-search-in")!;
    expect(select.textContent).toContain("All my directories");
    expect(select.textContent).toContain("Canned Guild");
  });

  it("draws a source's results with their membership lines", async () => {
    stubDirectory();
    const host = document.createElement("div");
    await openBrowse(host);
    expect(host.querySelector(".shop-result")).not.toBeNull();
    expect(host.querySelector(".evidence-membership")?.textContent).toContain("Canned Guild");
    expect(host.querySelector(".shop-filter-panel")).not.toBeNull();
  });

  it("offers a newly added directory in the Search in choice", async () => {
    let sources: Array<{ did: string; label: string }> = [];
    stubRpc({
      "directory.sources": () => ({ sources }),
      "directory.add-source": () => {
        sources = [{ did: SOURCE, label: "Canned Guild" }];
        return { source: sources[0], probe: null };
      },
    });
    const host = document.createElement("div");
    await renderDirectory(host);
    expect(host.querySelector(".directory-search-in")?.textContent).not.toContain("Canned Guild");
    host.querySelector<HTMLInputElement>(".add-source-did")!.value = SOURCE;
    host.querySelector<HTMLButtonElement>(".add-source-btn")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".directory-search-in")?.textContent).toContain("Canned Guild"),
    );
  });

  it("keeps the chosen facets when Search runs in one directory", async () => {
    const queries: Array<Record<string, unknown>> = [];
    stubRpc({
      "directory.sources": () => ({ sources: [{ did: SOURCE, label: "Canned Guild" }] }),
      "directory.browse-source": (params) => {
        const query = (params as { query: Record<string, unknown> }).query;
        queries.push(query);
        const result = resultFor("int_1");
        const answer = answerFor([result]);
        answer.facets = {
          categories: [],
          attributes: [{ code: "size", values: [{ code: "m", count: 1 }] }],
        };
        return { answer, checks: [checkFor("int_1")] };
      },
    });
    const host = document.createElement("div");
    await openBrowse(host);
    const facet = host.querySelector<HTMLInputElement>(
      '.shop-facet input[data-code="size"][data-value="m"]',
    )!;
    facet.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    facet.dispatchEvent(new Event("change", { bubbles: true }));
    await vi.waitFor(() =>
      expect(queries[queries.length - 1]?.["attributes"]).toEqual([
        { op: "in", code: "size", values: ["m"] },
      ]),
    );
    const search = host.querySelector<HTMLInputElement>(".search-text-input")!;
    await vi.waitFor(() =>
      expect(host.querySelector<HTMLButtonElement>("button.run-search")!.disabled).toBe(false),
    );
    search.value = "kurta";
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(queries[queries.length - 1]?.["text"]).toBe("kurta"));
    expect(queries[queries.length - 1]?.["attributes"]).toEqual([
      { op: "in", code: "size", values: ["m"] },
    ]);
  });

  it("makes no call while typing until Search is pressed", async () => {
    const calls = stubDirectory();
    const host = document.createElement("div");
    await openBrowse(host);
    expect(calls()).toBe(1);
    const search = host.querySelector<HTMLInputElement>(".search-text-input")!;
    search.value = "kurta";
    search.dispatchEvent(new Event("input"));
    expect(calls()).toBe(1);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(calls()).toBe(2));
  });
});
