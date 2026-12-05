import { afterEach, describe, expect, it, vi } from "vitest";
import HINDI from "../i18n/hi.ftl?raw";
import { activate, activateWith } from "../i18n/i18n";
import { stubRpc } from "../testing/stub-rpc";
import type { MergedHit } from "../directory/search";
import { setTabOpener } from "../navigation";
import { bytesToBase64url } from "../images/codec";
import { clearImageCache } from "../images/cache";
import { membershipLine, renderDirectory } from "./directory";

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

const OUT_OF_SCOPE = {
  state: "out-of-scope" as const,
  credential_record_id: "rec_c",
  outside: ["gardening"],
};

const VALID = {
  state: "valid" as const,
  credential_record_id: "rec_c",
  issuer: "did:key:zIssuer",
  synorg_name: "Canned Guild",
  scope: { categories: ["canning"], area: [] },
  expires_at_secs: NOW + 86400,
  revocations_checked_as_of_secs: NOW,
};

function stubCheckStanding(reply: unknown) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({ ok: true, json: async () => ({ result: reply }) })),
  );
}

function cardLine(): HTMLElement {
  return membershipLine(
    { directory: "did:key:zDirectory", record_id: "rec_1", received_at_secs: NOW, membership: OUT_OF_SCOPE },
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
  it("keeps the listing's own verdict when the person checks again", async () => {
    // `check-standing` judges the listing owner with no listing, so it says
    // "valid" for a credential that does not cover this listing's category.
    stubCheckStanding({ verdict: VALID, as_of_secs: NOW, refreshed: true });
    const line = cardLine();
    expect(line.querySelector(".evidence-membership")?.textContent).toContain(
      "Membership does not cover this listing: gardening",
    );

    await clickCheck(line);

    expect(line.querySelector(".evidence-membership")?.textContent).toContain(
      "Membership does not cover this listing: gardening",
    );
    const fresh = line.querySelector(".evidence-membership-fresh")?.textContent ?? "";
    expect(fresh).toContain("not tied to this listing");
    expect(fresh).toContain("Member of Canned Guild");
    expect(line.querySelector(".membership-check-status")?.textContent).toBe("Checked just now.");
  });

  it("says a changed issuer is a different group, not an unreachable directory", async () => {
    stubCheckStanding({ verdict: { state: "unknown", reason: "issuer-changed" }, refreshed: false });
    const line = cardLine();

    await clickCheck(line);

    const status = line.querySelector(".membership-check-status")?.textContent ?? "";
    expect(status).toContain("different group");
    expect(status).not.toContain("Could not reach");
    expect(line.querySelector(".evidence-membership-fresh")?.textContent).toBe("");
  });

  it("still says the directory could not be reached when it could not", async () => {
    stubCheckStanding({ verdict: VALID, as_of_secs: NOW - 7200, refreshed: false, error: "timed out" });
    const line = cardLine();

    await clickCheck(line);

    expect(line.querySelector(".membership-check-status")?.textContent).toContain(
      "Could not reach this directory. Showing what was checked 2 hours ago.",
    );
  });
});

describe("the revocation line of a search hit", () => {
  afterEach(async () => {
    await activate("en");
  });

  async function revocationLine(status: string): Promise<string> {
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": () => ({
        run_id: "run",
        outcomes: [],
        hits: [{ ...HIT, revocation_status: status }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderDirectory(host);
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
      "directory.sources": () => ({ sources: [] }),
      "directory.find": (params) => {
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
    await renderDirectory(hostEn);
    const filterEn = hostEn.querySelector<HTMLInputElement>(".search-categories .picker-filter")!;
    filterEn.value = "Bicycle repair";
    filterEn.dispatchEvent(new Event("input"));
    const optEn = hostEn.querySelector<HTMLButtonElement>('.search-categories .picker-option[data-code="bicycle-repair"]')!;
    optEn.click();
    hostEn.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(capturedQueryEn).toBeDefined());
    const queryEn = capturedQueryEn?.query as Record<string, unknown>;
    expect(queryEn?.categories).toEqual(["bicycle-repair"]);

    // Hindi
    await activate("hi");
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": (params) => {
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
    await renderDirectory(hostHi);
    const filterHi = hostHi.querySelector<HTMLInputElement>(".search-categories .picker-filter")!;
    filterHi.value = "साइकिल";
    filterHi.dispatchEvent(new Event("input"));
    const optHi = hostHi.querySelector<HTMLButtonElement>('.search-categories .picker-option[data-code="bicycle-repair"]')!;
    optHi.click();
    hostHi.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(capturedQueryHi).toBeDefined());
    const queryHi = capturedQueryHi?.query as Record<string, unknown>;
    expect(queryHi?.categories).toEqual(["bicycle-repair"]);

    expect(queryHi?.categories).toEqual(queryEn?.categories);
  });

  it("shows hit categories as labels and an own code as it came", async () => {
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": () => ({
        run_id: "run-labels",
        outcomes: [],
        hits: [{ ...HIT, categories: ["bicycle-repair", "my-own-category"] }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderDirectory(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-categories")).not.toBeNull());
    expect(host.querySelector(".hit-categories")!.textContent).toBe(
      "Categories: Bicycle Repair, my-own-category",
    );
  });

  it("a directory hit with a translation shows the best version and the note; a hit without one shows no note", async () => {
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": () => ({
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
    await renderDirectory(host);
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
      "directory.sources": () => ({ sources: [] }),
      "directory.run-envelope": () => ({ envelope: "signed-env" }),
      "conversation.open": (params) => {
        openedAddress = (params as { address: string }).address;
        return { conversation_id: "conv-1" };
      },
      "directory.find": () => ({
        run_id: "run-ask",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderDirectory(host);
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
      "directory.sources": () => ({ sources: [] }),
      "directory.run-envelope": () => ({ envelope: "signed-env" }),
      "conversation.open": () => openPromise,
      "directory.find": () => ({
        run_id: "run-disable",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderDirectory(host);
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
      "directory.sources": () => ({ sources: [] }),
      "directory.run-envelope": () => ({ envelope: null }),
      "directory.find": () => ({
        run_id: "run-gone",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderDirectory(host);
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
      "directory.sources": () => ({ sources: [] }),
      "directory.run-envelope": () => ({ envelope: "signed-env" }),
      "conversation.open": () => new Error("peer unreachable"),
      "directory.find": () => ({
        run_id: "run-failed",
        outcomes: [],
        hits: [HIT],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderDirectory(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".search-hit")).not.toBeNull());

    const askBtn = host.querySelector<HTMLButtonElement>("button.hit-engage");
    askBtn?.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".hit-engage-out")?.textContent).toContain("Could not open: peer unreachable"),
    );
  });

  it("a hit shows its price and product unit", async () => {
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": () => ({
        run_id: "run-price",
        outcomes: [],
        hits: [
          {
            ...HIT,
            price: { currency: "INR", model: "fixed", amount_minor: 120_000 },
            unit: "piece",
          },
        ],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderDirectory(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-price")).not.toBeNull());
    const price = host.querySelector(".hit-price")?.textContent ?? "";
    expect(price).toContain("1,200");
    expect(price).toContain("piece");
  });

  it("Open shop and Open open the shop tab with the signed address", async () => {
    const opened = vi.fn().mockResolvedValue(undefined);
    setTabOpener(opened);
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": () => ({
        run_id: "run-open",
        outcomes: [],
        hits: [{ ...HIT, shop_address: "did:key:zShop" }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });
    const host = document.createElement("div");
    await renderDirectory(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-open-shop")).not.toBeNull());

    host.querySelector<HTMLButtonElement>(".hit-open-shop")!.click();
    expect(opened).toHaveBeenCalledWith("shop", {
      ownerDid: "did:key:zListingOwner",
      shopAddress: "did:key:zShop",
    });
    host.querySelector<HTMLButtonElement>(".hit-open")!.click();
    expect(opened).toHaveBeenCalledWith("shop", {
      ownerDid: "did:key:zListingOwner",
      shopAddress: "did:key:zShop",
      intentId: "int_1",
    });
  });

  it("unverified hit has no Ask action button", async () => {
    stubRpc({
      "directory.sources": () => ({ sources: [] }),
      "directory.find": () => ({
        run_id: "run-unverified",
        outcomes: [],
        hits: [{ ...HIT, verified: false }],
        hits_truncated: false,
        refused: [],
        refused_truncated: false,
      }),
    });

    const host = document.createElement("div");
    await renderDirectory(host);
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
    const calls = stubRpc({ "directory.find": () => findReply(hit), ...handlers });
    const host = document.createElement("div");
    await renderDirectory(host);
    host.querySelector<HTMLButtonElement>("button.run-search")!.click();
    await vi.waitFor(() => expect(host.querySelectorAll(".search-hit")).toHaveLength(1));
    return { host, calls, hit };
  }

  it("a hit makes no call before the tap", async () => {
    const { host, calls } = await search({});
    expect(calls.some((c) => c.method === "directory.shop-call")).toBe(false);
    expect(host.querySelector(".search-hit img")).toBeNull();
    expect(host.querySelector("button.hit-show-photo")).not.toBeNull();
  });

  it("a tap shows the image when the hash matches", async () => {
    const { host, hit } = await search({
      "directory.shop-call": () => answer(hit_hash(hit)),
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
      "directory.shop-call": () => answer(hit_hash(hit), new Uint8Array([1, 2, 3])),
    });
    host.querySelector<HTMLButtonElement>("button.hit-show-photo")!.click();
    await vi.waitFor(() =>
      expect(host.querySelector(".hit-photo-unavailable")).not.toBeNull(),
    );
  });

  it("a second tap on the same photo makes no call", async () => {
    const { host, calls, hit } = await search({
      "directory.shop-call": () => answer(hit_hash(hit)),
    });
    const button = host.querySelector<HTMLButtonElement>("button.hit-show-photo")!;
    button.click();
    await vi.waitFor(() => expect(host.querySelector(".hit-photo-img")).not.toBeNull());
    button.click();
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(calls.filter((c) => c.method === "directory.shop-call")).toHaveLength(1);
  });
});

function hit_hash(hit: MergedHit): string {
  return hit.thumb_hash ?? "";
}
