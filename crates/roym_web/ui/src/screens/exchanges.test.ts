import { afterEach, describe, expect, it, vi } from "vitest";
import HINDI from "../i18n/hi.ftl?raw";
import { activate, activateWith } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import type { MergedHit } from "../exchanges/search";
import { setTabOpener } from "../navigation";
import { bytesToBase64url } from "../images/codec";
import { clearImageCache } from "../images/cache";
import { renderExchanges } from "./exchanges";
import { membershipLine } from "../exchanges/hit_card";

const NOW = Math.floor(Date.now() / 1000);

const HIT: MergedHit = {
  intent_id: "int_1",
  record_id: "rec_1",
  issuer: "did:key:zListingOwner",
  title: "Jam",
  summary: "",
  categories: ["gardening"],
  conversation_address: "did:key:zConversation",
  status: "active",
  verified: true,
  revocation_status: "none",
  age_secs: 10,
  sources: [],
  versions_differ: false,
  lang: "en",
  translations: [],
};

const VALID = {
  kind: "verdict" as const,
  issuer_did: "did:key:zIssuer",
  state: "valid" as const,
  credential_record_id: "rec_c",
  issuer: "did:key:zIssuer",
  synorg_name: "Canned Guild",
  scope: { categories: ["canning"], area: [] },
  expires_at_secs: NOW + 86400,
  revocations_checked_as_of_secs: NOW,
};

function stubCheckStatus(reply: unknown) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({ ok: true, json: async () => ({ result: reply }) })),
  );
}

function validCardLine(): HTMLElement {
  return membershipLine(
    { source: "did:key:zExchange", record_id: "rec_1", received_at_secs: NOW, membership: VALID },
    HIT,
  );
}

async function clickCheck(line: HTMLElement) {
  (line.querySelector(".check-membership") as HTMLButtonElement).click();
  await vi.waitFor(() =>
    expect(line.querySelector(".membership-check-status")?.textContent).not.toBe(""),
  );
}

afterEach(() => {
  vi.unstubAllGlobals();
  setTabOpener(null);
});

describe("a search card's membership line", () => {
  it("keeps the listing's own label when the person checks again", async () => {
    stubCheckStatus({ verdict: VALID, as_of_secs: NOW, refreshed: true });
    const line = validCardLine();
    expect(line.querySelector(".evidence-membership")?.textContent).toContain(
      "Member of Canned Guild",
    );

    await clickCheck(line);

    expect(line.querySelector(".evidence-membership")?.textContent).toContain(
      "Member of Canned Guild",
    );
    const fresh = line.querySelector(".evidence-membership-fresh")?.textContent ?? "";
    expect(fresh).toContain("not tied to this listing");
    expect(fresh).toContain("Member of Canned Guild");
    expect(line.querySelector(".membership-check-status")?.textContent).toBe("Checked just now.");
  });

  it("reads an unknown authority label without a check button", () => {
    const line = membershipLine(
      {
        source: "did:key:zExchange",
        record_id: "rec_1",
        received_at_secs: NOW,
        membership: { kind: "unknown-authority", issuer_did: "did:key:zIssuer" },
      },
      HIT,
    );
    expect(line.querySelector(".evidence-membership")?.textContent).toContain("unknown authority");
    expect(line.querySelector(".check-membership")).toBeNull();
  });

  it("offers Check again for a trusted authority's non-valid verdict too", async () => {
    const suspended = {
      kind: "verdict" as const,
      issuer_did: "did:key:zGuild",
      state: "suspended" as const,
      decision_record_id: "rec_d",
      scope: { kind: "membership" as const },
      rule: "r1",
      reason: "late",
      since_secs: NOW - 60,
    };
    const calls = stubRpc({
      "exchange.check-status": () => ({
        verdict: { ...suspended, state: "valid", credential_record_id: "rec_c", issuer: "did:key:zGuild", synorg_name: "Guild", scope: { categories: ["gardening"], area: [] }, expires_at_secs: NOW + 86400, revocations_checked_as_of_secs: NOW },
        as_of_secs: NOW,
        refreshed: true,
      }),
    });
    const line = membershipLine(
      { source: "did:key:zExchange", record_id: "rec_1", received_at_secs: NOW, membership: suspended },
      HIT,
    );
    expect(line.querySelector(".evidence-membership")?.textContent).toContain("Membership suspended");
    await clickCheck(line);
    const call = calls.find((c) => c.method === "exchange.check-status");
    expect(call?.params).toEqual({ issuer_did: "did:key:zGuild", member_did: HIT.issuer });
    expect(line.querySelector(".evidence-membership-fresh")?.textContent).toContain("Member of");
  });

  it("still says the exchange could not be reached when it could not", async () => {
    stubCheckStatus({ verdict: VALID, as_of_secs: NOW - 7200, refreshed: false, error: "timed out" });
    const line = validCardLine();

    await clickCheck(line);

    expect(line.querySelector(".membership-check-status")?.textContent).toContain(
      "Could not reach this exchange. Showing what was checked 2 hours ago.",
    );
  });
});

describe("the revocation line of a search hit", () => {
  afterEach(async () => {
    await activate("en");
  });

  async function revocationLine(status: string): Promise<string> {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": () => ({
        run_id: "run",
        outcomes: [],
        hits: [{ ...HIT, revocation_status: status }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".evidence-revocation")).not.toBeNull());
    return host.querySelector(".evidence-revocation")!.textContent ?? "";
  }

  it("shows the status as it is in English", async () => {
    expect(await revocationLine("good")).toBe("revocation: good");
    expect(await revocationLine("unknown")).toBe("revocation: unknown");
  });

  it("shows a Hindi word for a known status, and any other status as it came", async () => {
    await activateWith("hi", { hi: async () => HINDI });
    expect(await revocationLine("good")).not.toContain("good");
    expect(await revocationLine("good")).toMatch(/[ऀ-ॿ]/);
    for (const status of ["constructor", "toString", "__proto__"]) {
      expect(await revocationLine(status)).toContain(status);
    }
  });
});

describe("category search and hit display", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    await activate("en");
  });

  it("a category search sends the same query in English and in Hindi", async () => {
    let capturedQueryEn: Record<string, unknown> | undefined;
    let capturedQueryHi: Record<string, unknown> | undefined;

    // English
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": (params) => {
        capturedQueryEn = params as Record<string, unknown>;
        return {
          run_id: "run-en",
          outcomes: [],
          hits: [],
          hits_truncated: false,
          refused: [],
          refused_truncated: false,
        };
      },
    });
    const hostEn = document.createElement("div");
    await renderExchanges(hostEn);
    const filterEn = hostEn.querySelector<HTMLInputElement>(".search-categories .picker-filter")!;
    filterEn.value = "Bicycle repair";
    filterEn.dispatchEvent(new Event("input"));
    const optEn = hostEn.querySelector<HTMLButtonElement>('.search-categories .picker-option[data-code="bicycle-repair"]')!;
    optEn.click();
    hostEn.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(capturedQueryEn).toBeDefined());
    const queryEn = capturedQueryEn?.query as Record<string, unknown>;
    expect(queryEn?.category).toBe("bicycle-repair");

    // Hindi
    await activate("hi");
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": (params) => {
        capturedQueryHi = params as Record<string, unknown>;
        return {
          run_id: "run-hi",
          outcomes: [],
          hits: [],
          hits_truncated: false,
          refused: [],
          refused_truncated: false,
        };
      },
    });
    const hostHi = document.createElement("div");
    await renderExchanges(hostHi);
    const filterHi = hostHi.querySelector<HTMLInputElement>(".search-categories .picker-filter")!;
    filterHi.value = "साइकिल";
    filterHi.dispatchEvent(new Event("input"));
    const optHi = hostHi.querySelector<HTMLButtonElement>('.search-categories .picker-option[data-code="bicycle-repair"]')!;
    optHi.click();
    hostHi.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(capturedQueryHi).toBeDefined());
    const queryHi = capturedQueryHi?.query as Record<string, unknown>;
    expect(queryHi?.category).toBe("bicycle-repair");

    expect(queryHi?.category).toEqual(queryEn?.category);
  });

  it("shows hit categories as labels and an own code as it came", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": () => ({
        run_id: "run-labels",
        outcomes: [],
        hits: [{ ...HIT, categories: ["bicycle-repair", "my-own-category"] }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-categories")).not.toBeNull());
    expect(host.querySelector(".hit-categories")!.textContent).toBe(
      "Categories: Bicycle Repair, my-own-category",
    );
  });

  it("an exchange hit with a translation shows the best version and the note; a hit without one shows no note", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": () => ({
        run_id: "run-trans",
        outcomes: [],
        hits: [
          {
            ...HIT,
            intent_id: "l_trans",
            lang: "hi",
            title: "झाड़ी कटाई",
            summary: "बगीचे की सफाई",
            translations: [
              {
                lang: "en",
                title: "Hedge trimming",
                summary: "Garden cleanup",
              },
            ],
          },
          {
            ...HIT,
            intent_id: "l_notrans",
            lang: "en",
            title: "Plumbing",
            summary: "Pipe fixing",
            translations: [],
          },
          {
            ...HIT,
            intent_id: "l_untitled",
            lang: "ta",
            title: "",
            summary: "No title service",
            translations: [],
          },
        ],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".search-hit")).toHaveLength(3));

    const hits = host.querySelectorAll(".search-hit");
    // Hit 1 with translation, reader in English: shows English title and summary + note
    expect(hits[0].querySelector(".hit-title")?.textContent).toBe("Hedge trimming");
    expect(hits[0].querySelector(".hit-title")?.getAttribute("lang")).toBe("en");
    expect(hits[0].querySelector(".hit-summary")?.textContent).toBe("Garden cleanup");
    expect(hits[0].querySelector(".hit-summary")?.getAttribute("lang")).toBe("en");
    expect(hits[0].querySelector(".record-text-note")?.textContent).toBe("Translated by the author from Hindi.");
    expect(hits[0].querySelector(".record-text-switch")?.textContent).toBe("Show the original");

    // Hit 2 without translation: shows original, no note or switch
    expect(hits[1].querySelector(".hit-title")?.textContent).toBe("Plumbing");
    expect(hits[1].querySelector(".hit-title")?.getAttribute("lang")).toBe("en");
    expect(hits[1].querySelector(".record-text-note")).toBeNull();
    expect(hits[1].querySelector(".record-text-switch")).toBeNull();

    // Hit 3 without title: shows "(untitled)" fallback without record's lang attribute
    expect(hits[2].querySelector(".hit-title")?.textContent).toBe("(untitled)");
    expect(hits[2].querySelector(".hit-title")?.hasAttribute("lang")).toBe(false);
    expect(hits[2].querySelector(".hit-summary")?.getAttribute("lang")).toBe("ta");
  });

  it("hit-engage button is named Ask and opens conversation with listing id and categories", async () => {
    let openedAddress: string | undefined;
    const openedTab = vi.fn().mockResolvedValue(undefined);
    setTabOpener(openedTab);

    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.run-envelope": () => ({ envelope: "signed-env" }),
      "conversation.open": (params) => {
        openedAddress = (params as { address: string }).address;
        return { conversation_id: "conv-1" };
      },
      "exchange.find": () => ({
        run_id: "run-ask",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());

    const askBtn = host.querySelector<HTMLButtonElement>("button.hit-engage");
    expect(askBtn).not.toBeNull();
    expect(askBtn?.textContent).toBe("Ask");

    askBtn?.click();
    await vi.waitFor(() => expect(openedAddress).toBe("did:key:zConversation"));
    expect(openedTab).toHaveBeenCalledWith("messages", {
      conversationId: "conv-1",
      preFill: {
        listingId: "int_1",
        categories: ["gardening"],
        description: "About: Jam",
      },
    });
    // engage-address was removed; output text is empty on successful open
    expect(host.querySelector(".hit-engage-out")?.textContent).toBe("");
  });

  it("hit-engage button disables while working and re-enables when done", async () => {
    let resolveOpen: ((val: { conversation_id: string }) => void) | undefined;
    const openPromise = new Promise<{ conversation_id: string }>((r) => {
      resolveOpen = r;
    });

    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.run-envelope": () => ({ envelope: "signed-env" }),
      "conversation.open": () => openPromise,
      "exchange.find": () => ({
        run_id: "run-disable",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());

    const askBtn = host.querySelector<HTMLButtonElement>("button.hit-engage")!;
    expect(askBtn.disabled).toBe(false);

    askBtn.click();
    await vi.waitFor(() => expect(askBtn.disabled).toBe(true));

    resolveOpen?.({ conversation_id: "conv-1" });
    await vi.waitFor(() => expect(askBtn.disabled).toBe(false));
  });

  it("hit-engage shows gone message if envelope is missing", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.run-envelope": () => ({ envelope: null }),
      "exchange.find": () => ({
        run_id: "run-gone",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());

    const askBtn = host.querySelector<HTMLButtonElement>("button.hit-engage");
    askBtn?.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".hit-engage-out")?.textContent).toBe(
        "The full listing is no longer in this run.",
      ),
    );
  });

  it("hit-engage shows failure message if conversation.open fails", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.run-envelope": () => ({ envelope: "signed-env" }),
      "conversation.open": () => new Error("peer unreachable"),
      "exchange.find": () => ({
        run_id: "run-failed",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());

    const askBtn = host.querySelector<HTMLButtonElement>("button.hit-engage");
    askBtn?.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".hit-engage-out")?.textContent).toContain("Could not open: peer unreachable"),
    );
  });

  it("unverified hit has no Ask action button", async () => {
    stubRpc({
      "exchange.sources": () => ({ sources: [] }),
      "exchange.find": () => ({
        run_id: "run-unverified",
        outcomes: [],
        hits: [{ ...HIT, verified: false }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());

    expect(host.querySelector("button.hit-engage")).toBeNull();
  });
});

describe("a hit's photo", () => {
  afterEach(async () => {
    vi.unstubAllGlobals();
    clearImageCache();
    await activate("en");
  });

  const THUMB = new Uint8Array([0xff, 0xd8, 0xff, 0xd9]);

  async function hitWithPhoto() {
    const digest = await crypto.subtle.digest("SHA-256", THUMB as unknown as BufferSource);
    const hash = Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, "0")).join("");
    return {
      ...HIT,
      shop_address: "did:key:zShop",
      thumb_hash: hash,
    } satisfies MergedHit;
  }

  function answer(hash: string, bytes = THUMB) {
    return {
      hash,
      media_type: "image/jpeg",
      bytes: bytes.length,
      offset: 0,
      data: bytesToBase64url(bytes),
      done: true,
    };
  }

  function findReply(hit: MergedHit) {
    return {
      run_id: "run_1",
      outcomes: [],
      hits: [hit],
      hits_truncated: false,
      refused: [],
      refused_truncated: false,
    };
  }

  async function search(handlers: Record<string, (params: Record<string, unknown>) => unknown>) {
    const hit = await hitWithPhoto();
    const calls = stubRpc({ "exchange.find": () => findReply(hit), ...handlers });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".search-hit")).toHaveLength(1));
    return { host, calls, hit };
  }

  it("a hit makes no call before the tap", async () => {
    const { host, calls } = await search({});
    expect(calls.some((c) => c.method === "exchange.shop-call")).toBe(false);
    expect(host.querySelector(".search-hit img")).toBeNull();
    expect(host.querySelector("button.hit-show-photo")).not.toBeNull();
  });

  it("a tap shows the image when the hash matches", async () => {
    const { host, hit } = await search({
      "exchange.shop-call": () => answer(hit_hash(hit)),
    });
    host.querySelector<HTMLButtonElement>("button.hit-show-photo")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".hit-photo-img")?.getAttribute("src")).toMatch(
        /^data:image\/jpeg;base64,/,
      ),
    );
  });

  it("a tap shows photo not available when the hash differs", async () => {
    const { host, hit } = await search({
      "exchange.shop-call": () => answer(hit_hash(hit), new Uint8Array([1, 2, 3])),
    });
    host.querySelector<HTMLButtonElement>("button.hit-show-photo")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".hit-photo-unavailable")).not.toBeNull(),
    );
  });

  it("a second tap on the same photo makes no call", async () => {
    const { host, calls, hit } = await search({
      "exchange.shop-call": () => answer(hit_hash(hit)),
    });
    const button = host.querySelector<HTMLButtonElement>("button.hit-show-photo")!;
    button.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-photo-img")).not.toBeNull());
    button.click();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(calls.filter((c) => c.method === "exchange.shop-call")).toHaveLength(1);
  });
});

describe("the trust offer after adding an exchange", () => {
  it("shows the name from the authority's own membership.info and the exchange label separately", async () => {
    let sources: Array<{ did: string; label: string }> = [];
    const calls = stubRpc({
      "exchange.sources": () => ({ sources }),
      "exchange.add-source": () => {
        sources = [{ did: "did:key:zExchange", label: "Exchange" }];
        return { source: sources[0], probe: null };
      },
      "exchange.probe-info": () => ({
        name: "Exchange Reported Name",
        issuer_did: "did:key:zIssuer",
        policy: {
          mode: "members",
          authorities: [
            { address: "did:key:zAuthority", issuer_did: "did:key:zIssuer", label: "Exchange Label" },
          ],
        },
      }),
      "trust.list": () => ({ authorities: [] }),
      "trust.probe": (params) => ({
        authority: {
          address: params.address,
          issuer_did: "did:key:zIssuer",
          name: "Authority Reported Name",
        },
      }),
    });
    const host = document.createElement("div");
    await renderExchanges(host);
    host.querySelector<HTMLInputElement>(".add-source-did")!.value = "did:key:zExchange";
    host.querySelector<HTMLButtonElement>(".add-source-btn")!.click();
    await vi.waitFor(() => expect(host.querySelector(".trust-offer-line")).not.toBeNull());
    expect(host.querySelector(".trust-offer-line")?.textContent).toContain("Authority Reported Name");
    expect(host.querySelector(".trust-offer-exchange-label")?.textContent).toContain("Exchange Label");
    expect(calls.find((c) => c.method === "trust.probe")?.params).toEqual({
      address: "did:key:zAuthority",
    });
  });
});

function hit_hash(hit: MergedHit): string {
  return hit.thumb_hash ?? "";
}
